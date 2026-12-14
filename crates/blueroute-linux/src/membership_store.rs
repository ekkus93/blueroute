use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind as IoErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use blueroute_core::{
    CoreError, DisplayName, ErrorKind, MembershipRegistry, MembershipRole, MembershipState,
    NetworkId, NetworkMembership, NodeId,
};

const FORMAT_HEADER_PREFIX: &str = "BLUEROUTE_MEMBERSHIP_V";
const LEGACY_FORMAT_VERSION: u32 = 1;
const V2_FORMAT_VERSION: u32 = 2;
const CURRENT_FORMAT_VERSION: u32 = 3;
/// P9-004 D7: v3 plus an uplink field on each network record. Written only when some network
/// records an uplink, so a registry without one stays byte-for-byte v3 (and readable by earlier
/// daemons); read and written only when the multi-hub schema is enabled.
const MULTI_HUB_FORMAT_VERSION: u32 = 4;
/// Only `experimental-join` daemon builds enable this (through the `multi-hub-schema` feature).
const MULTI_HUB_SCHEMA: bool = cfg!(feature = "multi-hub-schema");
const MEMBERSHIP_FILE_MODE: u32 = 0o600;
static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

/// Durable file-backed registry of known BlueRoute networks and peer membership/trust facts.
///
/// Files carry explicit schema versions. Supported older schemas are migrated through
/// ordered steps, validated as the current schema, and atomically rewritten. Transient
/// membership states (`Joining` and `Leaving`) are rejected rather than persisted,
/// because a restart must recover a stable fact rather than resume an in-flight operation.
pub struct NetworkMembershipStore {
    path: PathBuf,
    /// Whether schema v4 (a hub's uplink) may be read and written. Off, a v4 file is refused as
    /// an earlier daemon refuses it, rather than read with its uplink ignored.
    multi_hub: bool,
}

impl NetworkMembershipStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            multi_hub: MULTI_HUB_SCHEMA,
        }
    }

    /// Tests, and builds that enable the multi-hub schema, may choose it per store.
    #[cfg(any(test, feature = "multi-hub-schema"))]
    pub fn with_multi_hub_schema(mut self, enabled: bool) -> Self {
        self.multi_hub = enabled;
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads all remembered networks. A missing file is an empty registry.
    pub fn load(&self) -> Result<MembershipRegistry, CoreError> {
        let metadata = match fs::symlink_metadata(&self.path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == IoErrorKind::NotFound => {
                return Ok(MembershipRegistry::default());
            }
            Err(error) => {
                return Err(persistence_error(
                    "failed to inspect the network membership state file",
                    error,
                ));
            }
        };

        if !metadata.file_type().is_file() {
            return Err(CoreError::new(
                ErrorKind::PersistenceError,
                "network membership state path is not a regular file",
            ));
        }

        self.enforce_owner_only_permissions(metadata.permissions().mode())?;
        let serialized = fs::read_to_string(&self.path).map_err(|error| {
            persistence_error("failed to read the network membership state file", error)
        })?;
        let migration = migrate_to_current(&serialized, self.multi_hub)?;
        let registry = parse_registry(&migration.serialized, self.multi_hub)?;
        if migration.migrated {
            self.save(&registry)?;
        }
        Ok(registry)
    }

    /// Atomically replaces the durable registry with the supplied stable state.
    pub fn save(&self, registry: &MembershipRegistry) -> Result<(), CoreError> {
        let serialized = serialize_registry(registry, self.multi_hub)?;
        self.ensure_parent_directory()?;
        self.validate_destination()?;

        let temporary_path = self.temporary_path()?;
        let result = self.write_temporary_and_replace(&temporary_path, &serialized);
        if result.is_err() {
            let _ = fs::remove_file(&temporary_path);
        }
        result
    }

    fn ensure_parent_directory(&self) -> Result<(), CoreError> {
        let parent = self.parent_directory();
        fs::create_dir_all(parent).map_err(|error| {
            persistence_error(
                "failed to create the network membership state directory",
                error,
            )
        })
    }

    fn validate_destination(&self) -> Result<(), CoreError> {
        match fs::symlink_metadata(&self.path) {
            Ok(metadata) if metadata.file_type().is_file() => Ok(()),
            Ok(_) => Err(CoreError::new(
                ErrorKind::PersistenceError,
                "network membership state path is not a regular file",
            )),
            Err(error) if error.kind() == IoErrorKind::NotFound => Ok(()),
            Err(error) => Err(persistence_error(
                "failed to inspect the network membership state file",
                error,
            )),
        }
    }

    fn temporary_path(&self) -> Result<PathBuf, CoreError> {
        let Some(file_name) = self.path.file_name() else {
            return Err(CoreError::new(
                ErrorKind::PersistenceError,
                "network membership state path must name a file",
            ));
        };
        let sequence = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
        let temporary_name = format!(
            ".{}.tmp-{}-{sequence}",
            file_name.to_string_lossy(),
            std::process::id()
        );
        Ok(self.parent_directory().join(temporary_name))
    }

    fn write_temporary_and_replace(
        &self,
        temporary_path: &Path,
        serialized: &str,
    ) -> Result<(), CoreError> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(MEMBERSHIP_FILE_MODE)
            .open(temporary_path)
            .map_err(|error| {
                persistence_error(
                    "failed to create a temporary network membership state file",
                    error,
                )
            })?;

        file.write_all(serialized.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|error| {
                persistence_error("failed to persist network membership state", error)
            })?;
        drop(file);

        fs::rename(temporary_path, &self.path).map_err(|error| {
            persistence_error("failed to replace the network membership state file", error)
        })?;
        sync_directory(self.parent_directory())
    }

    fn enforce_owner_only_permissions(&self, current_mode: u32) -> Result<(), CoreError> {
        if current_mode & 0o077 == 0 {
            return Ok(());
        }

        fs::set_permissions(&self.path, fs::Permissions::from_mode(MEMBERSHIP_FILE_MODE)).map_err(
            |error| persistence_error("failed to secure the network membership state file", error),
        )
    }

    fn parent_directory(&self) -> &Path {
        match self.path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
struct MigrationResult {
    serialized: String,
    migrated: bool,
}

fn migrate_to_current(serialized: &str, multi_hub: bool) -> Result<MigrationResult, CoreError> {
    let original_version = detect_format_version(serialized)?;
    if original_version == MULTI_HUB_FORMAT_VERSION && multi_hub {
        // v4 is v3 plus uplinks; it is read as it is and never rewritten down to v3.
        return Ok(MigrationResult {
            serialized: serialized.to_owned(),
            migrated: false,
        });
    }
    if original_version == MULTI_HUB_FORMAT_VERSION {
        return Err(CoreError::new(
            ErrorKind::PersistenceError,
            "network membership state uses the multi-hub schema version 4, which this build does \
             not enable",
        ));
    }
    if original_version > CURRENT_FORMAT_VERSION {
        return Err(CoreError::new(
            ErrorKind::PersistenceError,
            format!(
                "network membership state uses unsupported future schema version {original_version}; current version is {CURRENT_FORMAT_VERSION}"
            ),
        ));
    }

    let mut version = original_version;
    let mut current = serialized.to_owned();
    while version < CURRENT_FORMAT_VERSION {
        current = match version {
            LEGACY_FORMAT_VERSION => migrate_v1_to_v2(&current)?,
            V2_FORMAT_VERSION => migrate_v2_to_v3(&current)?,
            _ => {
                return Err(CoreError::new(
                    ErrorKind::PersistenceError,
                    format!(
                        "no network membership migration path exists from schema version {version}"
                    ),
                ));
            }
        };
        version += 1;
    }

    Ok(MigrationResult {
        serialized: current,
        migrated: original_version != CURRENT_FORMAT_VERSION,
    })
}

fn detect_format_version(serialized: &str) -> Result<u32, CoreError> {
    let header = serialized
        .lines()
        .next()
        .ok_or_else(|| malformed_state("missing membership format header"))?;
    let version = header
        .strip_prefix(FORMAT_HEADER_PREFIX)
        .ok_or_else(|| malformed_state("unsupported or missing membership format header"))?;
    if version.is_empty() || !version.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(malformed_state("membership format version is invalid"));
    }

    version
        .parse::<u32>()
        .map_err(|error| malformed_value(1, "invalid membership format version", error))
}

fn migrate_v1_to_v2(serialized: &str) -> Result<String, CoreError> {
    let legacy_header = format_header(LEGACY_FORMAT_VERSION);
    let current_header = format_header(V2_FORMAT_VERSION);
    let mut lines = serialized.lines();
    if lines.next() != Some(legacy_header.as_str()) {
        return Err(CoreError::new(
            ErrorKind::PersistenceError,
            "network membership v1 migration received the wrong source schema",
        ));
    }

    let mut migrated = String::new();
    migrated.push_str(&current_header);
    migrated.push('\n');
    for line in lines {
        migrated.push_str(line);
        migrated.push('\n');
    }

    // v1 -> v2 only changes the header; the result is a valid v2 document.
    Ok(migrated)
}

/// v2 -> v3 adds the network `role` field. Joining was never enabled before v3, so every v2
/// `member` row is a hosted network; a `not-member` row has no role.
fn migrate_v2_to_v3(serialized: &str) -> Result<String, CoreError> {
    let v2_header = format_header(V2_FORMAT_VERSION);
    let mut lines = serialized.lines();
    if lines.next() != Some(v2_header.as_str()) {
        return Err(CoreError::new(
            ErrorKind::PersistenceError,
            "network membership v2 migration received the wrong source schema",
        ));
    }
    let mut migrated = format_header(CURRENT_FORMAT_VERSION);
    migrated.push('\n');
    for (offset, line) in lines.enumerate() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.first() == Some(&"network") {
            if fields.len() != 4 {
                return Err(malformed_line(
                    offset + 2,
                    "v2 network record must have 4 fields",
                ));
            }
            let role = if fields[2] == "member" {
                "host"
            } else {
                "none"
            };
            migrated.push_str(&format!("{line}\t{role}\n"));
        } else {
            migrated.push_str(line);
            migrated.push('\n');
        }
    }
    // Validate the complete migrated document before any caller may rewrite disk state.
    parse_registry(&migrated, false)?;
    Ok(migrated)
}

fn format_header(version: u32) -> String {
    format!("{FORMAT_HEADER_PREFIX}{version}")
}

fn serialize_registry(registry: &MembershipRegistry, multi_hub: bool) -> Result<String, CoreError> {
    let v4 = registry
        .networks()
        .any(|membership| membership.uplink.is_some());
    if v4 && !multi_hub {
        return Err(CoreError::new(
            ErrorKind::PersistenceError,
            "cannot persist a hub uplink: the multi-hub schema is not enabled in this build",
        ));
    }
    let mut output = format_header(if v4 {
        MULTI_HUB_FORMAT_VERSION
    } else {
        CURRENT_FORMAT_VERSION
    });
    output.push('\n');

    for membership in registry.networks() {
        if membership.network_id == NetworkId::from_bytes([0; 16]) {
            return Err(malformed_state(
                "cannot persist an all-zero network identity",
            ));
        }
        let state = durable_state_code(membership.state)?;
        let encoded_name = encode_hex(membership.network_name.as_str().as_bytes());
        let role = durable_role_code(membership.state, membership.role)?;
        output.push_str(&format!(
            "network\t{}\t{state}\t{encoded_name}\t{role}",
            membership.network_id
        ));
        if v4 {
            output.push('\t');
            output.push_str(&durable_uplink_code(membership)?);
        }
        output.push('\n');

        for peer in membership.peers() {
            if peer.node_id == NodeId::from_bytes([0; 16]) {
                return Err(malformed_state("cannot persist an all-zero peer identity"));
            }
            output.push_str(&format!(
                "peer\t{}\t{}\t{}\t{}\n",
                membership.network_id,
                peer.node_id,
                bool_code(peer.is_member()),
                bool_code(peer.is_trusted())
            ));
        }
    }

    Ok(output)
}

fn parse_registry(serialized: &str, multi_hub: bool) -> Result<MembershipRegistry, CoreError> {
    let mut lines = serialized.lines();
    let header = lines.next();
    let v4 = multi_hub && header == Some(format_header(MULTI_HUB_FORMAT_VERSION).as_str());
    if !v4 && header != Some(format_header(CURRENT_FORMAT_VERSION).as_str()) {
        return Err(malformed_state(
            "unsupported or missing current membership format header",
        ));
    }

    let mut registry = MembershipRegistry::default();
    for (offset, line) in lines.enumerate() {
        let line_number = offset + 2;
        if line.is_empty() {
            return Err(malformed_line(line_number, "blank records are not allowed"));
        }

        let mut fields = line.split('\t');
        let record_type = fields
            .next()
            .ok_or_else(|| malformed_line(line_number, "missing record type"))?;
        match record_type {
            "network" => parse_network_record(&mut registry, &mut fields, line_number, v4)?,
            "peer" => parse_peer_record(&mut registry, &mut fields, line_number)?,
            _ => return Err(malformed_line(line_number, "unknown record type")),
        }
        if fields.next().is_some() {
            return Err(malformed_line(line_number, "record has too many fields"));
        }
    }

    Ok(registry)
}

fn parse_network_record<'a>(
    registry: &mut MembershipRegistry,
    fields: &mut impl Iterator<Item = &'a str>,
    line_number: usize,
    v4: bool,
) -> Result<(), CoreError> {
    let network_id = required_field(fields, line_number, "network id")?
        .parse::<NetworkId>()
        .map_err(|error| malformed_value(line_number, "invalid network id", error))?;
    if network_id == NetworkId::from_bytes([0; 16]) {
        return Err(malformed_line(
            line_number,
            "all-zero network identity is invalid",
        ));
    }
    if registry.network(&network_id).is_some() {
        return Err(malformed_line(line_number, "duplicate network record"));
    }

    let state = parse_durable_state(
        required_field(fields, line_number, "membership state")?,
        line_number,
    )?;
    let encoded_name = required_field(fields, line_number, "network name")?;
    let name_bytes = decode_hex(encoded_name, line_number)?;
    let name = String::from_utf8(name_bytes)
        .map_err(|error| malformed_value(line_number, "network name is not valid UTF-8", error))?;
    let display_name = DisplayName::new(name)
        .map_err(|error| malformed_value(line_number, "invalid network name", error))?;

    let role = parse_durable_role(
        required_field(fields, line_number, "membership role")?,
        state,
        line_number,
    )?;

    let mut membership = NetworkMembership::new(network_id, display_name);
    membership.state = state;
    membership.role = role;
    if v4 {
        membership.uplink = parse_durable_uplink(
            required_field(fields, line_number, "hub uplink")?,
            &membership,
            line_number,
        )?;
    }
    registry.remember_network(membership);
    Ok(())
}

fn parse_peer_record<'a>(
    registry: &mut MembershipRegistry,
    fields: &mut impl Iterator<Item = &'a str>,
    line_number: usize,
) -> Result<(), CoreError> {
    let network_id = required_field(fields, line_number, "network id")?
        .parse::<NetworkId>()
        .map_err(|error| malformed_value(line_number, "invalid network id", error))?;
    let node_id = required_field(fields, line_number, "peer node id")?
        .parse::<NodeId>()
        .map_err(|error| malformed_value(line_number, "invalid peer node id", error))?;
    if network_id == NetworkId::from_bytes([0; 16]) || node_id == NodeId::from_bytes([0; 16]) {
        return Err(malformed_line(
            line_number,
            "all-zero network or peer identity is invalid",
        ));
    }
    let member = parse_bool(
        required_field(fields, line_number, "peer member flag")?,
        line_number,
    )?;
    let trusted = parse_bool(
        required_field(fields, line_number, "peer trust flag")?,
        line_number,
    )?;

    let membership = registry.network_mut(&network_id).ok_or_else(|| {
        malformed_line(
            line_number,
            "peer record refers to a network that has not been declared",
        )
    })?;
    if membership.is_peer_known(&node_id) {
        return Err(malformed_line(line_number, "duplicate peer record"));
    }

    membership.remember_peer(node_id);
    membership.set_peer_member(node_id, member);
    if trusted {
        membership.trust_peer(node_id);
    }
    Ok(())
}

fn required_field<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    line_number: usize,
    field_name: &str,
) -> Result<&'a str, CoreError> {
    fields
        .next()
        .ok_or_else(|| malformed_line(line_number, &format!("missing {field_name}")))
}

fn durable_state_code(state: MembershipState) -> Result<&'static str, CoreError> {
    match state {
        MembershipState::NotMember => Ok("not-member"),
        MembershipState::Member => Ok("member"),
        MembershipState::Joining | MembershipState::Leaving => Err(CoreError::new(
            ErrorKind::PersistenceError,
            "cannot persist a transient network membership state",
        )),
    }
}

fn parse_durable_state(value: &str, line_number: usize) -> Result<MembershipState, CoreError> {
    match value {
        "not-member" => Ok(MembershipState::NotMember),
        "member" => Ok(MembershipState::Member),
        _ => Err(malformed_line(line_number, "invalid membership state")),
    }
}

/// A role is meaningful only while `Member`. A `Member` without one is representable on purpose
/// ("unknown"); callers must refuse to act on it.
fn durable_role_code(
    state: MembershipState,
    role: Option<MembershipRole>,
) -> Result<&'static str, CoreError> {
    match (state, role) {
        (MembershipState::Member, Some(MembershipRole::Host)) => Ok("host"),
        (MembershipState::Member, Some(MembershipRole::Client)) => Ok("client"),
        (MembershipState::Member, None) | (MembershipState::NotMember, None) => Ok("none"),
        (MembershipState::NotMember, Some(_)) => Err(CoreError::new(
            ErrorKind::PersistenceError,
            "cannot persist a membership role for a network this node is not a member of",
        )),
        (MembershipState::Joining | MembershipState::Leaving, _) => Err(CoreError::new(
            ErrorKind::PersistenceError,
            "cannot persist a transient network membership state",
        )),
    }
}

/// v4 only. An uplink is meaningful only on a hosting member: a hub attached to a parent hub.
fn durable_uplink_code(membership: &NetworkMembership) -> Result<String, CoreError> {
    match membership.uplink {
        None => Ok("none".to_owned()),
        Some(uplink) if uplink == NodeId::from_bytes([0; 16]) => {
            Err(malformed_state("cannot persist an all-zero hub uplink"))
        }
        Some(uplink)
            if membership.state == MembershipState::Member
                && membership.role == Some(MembershipRole::Host) =>
        {
            Ok(uplink.to_string())
        }
        Some(_) => Err(CoreError::new(
            ErrorKind::PersistenceError,
            "cannot persist a hub uplink for a network this node does not host",
        )),
    }
}

fn parse_durable_uplink(
    value: &str,
    membership: &NetworkMembership,
    line_number: usize,
) -> Result<Option<NodeId>, CoreError> {
    if value == "none" {
        return Ok(None);
    }
    let uplink = value
        .parse::<NodeId>()
        .map_err(|error| malformed_value(line_number, "invalid hub uplink", error))?;
    if uplink == NodeId::from_bytes([0; 16]) {
        return Err(malformed_line(
            line_number,
            "all-zero hub uplink is invalid",
        ));
    }
    if membership.state != MembershipState::Member || membership.role != Some(MembershipRole::Host)
    {
        return Err(malformed_line(
            line_number,
            "a hub uplink requires a hosting member",
        ));
    }
    Ok(Some(uplink))
}

fn parse_durable_role(
    value: &str,
    state: MembershipState,
    line_number: usize,
) -> Result<Option<MembershipRole>, CoreError> {
    let role = match value {
        "host" => Some(MembershipRole::Host),
        "client" => Some(MembershipRole::Client),
        "none" => None,
        _ => return Err(malformed_line(line_number, "invalid membership role")),
    };
    if role.is_some() && state != MembershipState::Member {
        return Err(malformed_line(
            line_number,
            "a membership role requires the member state",
        ));
    }
    Ok(role)
}

const fn bool_code(value: bool) -> &'static str {
    if value { "1" } else { "0" }
}

fn parse_bool(value: &str, line_number: usize) -> Result<bool, CoreError> {
    match value {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(malformed_line(line_number, "invalid boolean flag")),
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

fn decode_hex(value: &str, line_number: usize) -> Result<Vec<u8>, CoreError> {
    let bytes = value.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(malformed_line(line_number, "hex field has an odd length"));
    }

    let mut output = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let high = decode_nibble(pair[0])
            .ok_or_else(|| malformed_line(line_number, "hex field contains invalid data"))?;
        let low = decode_nibble(pair[1])
            .ok_or_else(|| malformed_line(line_number, "hex field contains invalid data"))?;
        output.push((high << 4) | low);
    }
    Ok(output)
}

const fn decode_nibble(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

fn sync_directory(path: &Path) -> Result<(), CoreError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| persistence_error("failed to sync the membership state directory", error))
}

fn persistence_error(message: &'static str, error: std::io::Error) -> CoreError {
    CoreError::with_diagnostic(ErrorKind::PersistenceError, message, error.to_string())
}

fn malformed_state(message: &str) -> CoreError {
    CoreError::new(
        ErrorKind::PersistenceError,
        format!("network membership state is malformed: {message}"),
    )
}

fn malformed_line(line_number: usize, message: &str) -> CoreError {
    malformed_state(&format!("line {line_number}: {message}"))
}

fn malformed_value(line_number: usize, message: &str, error: impl std::fmt::Display) -> CoreError {
    CoreError::with_diagnostic(
        ErrorKind::PersistenceError,
        format!("network membership state is malformed: line {line_number}: {message}"),
        error.to_string(),
    )
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    static NEXT_TEST_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let sequence = NEXT_TEST_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "blueroute-membership-test-{}-{sequence}",
                std::process::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn state_path(&self) -> PathBuf {
            self.0.join("memberships-v1")
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn network(value: u8, name: &str, member: bool) -> NetworkMembership {
        let mut membership = NetworkMembership::new(
            NetworkId::from_bytes([value; 16]),
            DisplayName::new(name).unwrap(),
        );
        if member {
            membership.state = MembershipState::Member;
        }
        membership
    }

    fn peer(value: u8) -> NodeId {
        NodeId::from_bytes([value; 16])
    }

    #[test]
    fn zero_identities_cannot_be_saved_or_loaded_as_durable_membership() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let store = NetworkMembershipStore::new(&path);
        let mut valid = network(3, "Valid network", true);
        valid.trust_peer(peer(4));
        let mut registry = MembershipRegistry::default();
        registry.remember_network(valid);
        store.save(&registry).unwrap();
        let original = fs::read_to_string(&path).unwrap();

        // A malformed in-memory registry cannot overwrite existing good state.
        let mut zero_network = MembershipRegistry::default();
        zero_network.remember_network(network(0, "Invalid network", true));
        assert_eq!(
            store.save(&zero_network).unwrap_err().kind(),
            ErrorKind::PersistenceError
        );
        let mut invalid_peer = network(3, "Invalid peer", true);
        invalid_peer.trust_peer(peer(0));
        let mut zero_peer = MembershipRegistry::default();
        zero_peer.remember_network(invalid_peer);
        assert_eq!(
            store.save(&zero_peer).unwrap_err().kind(),
            ErrorKind::PersistenceError
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), original);

        // Existing on-disk state is never silently accepted or rewritten
        // when a syntactically valid identifier is the reserved zero sentinel.
        let network_id = NetworkId::from_bytes([3; 16]).to_string();
        let zero_network_id = NetworkId::from_bytes([0; 16]).to_string();
        let invalid_network_file = original.replace(&network_id, &zero_network_id);
        fs::write(&path, &invalid_network_file).unwrap();
        assert_eq!(
            store.load().unwrap_err().kind(),
            ErrorKind::PersistenceError
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), invalid_network_file);

        let invalid_peer_file = original.replace(&peer(4).to_string(), &peer(0).to_string());
        fs::write(&path, &invalid_peer_file).unwrap();
        assert_eq!(
            store.load().unwrap_err().kind(),
            ErrorKind::PersistenceError
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), invalid_peer_file);
        fs::write(&path, &original).unwrap();
        assert!(
            store
                .load()
                .unwrap()
                .network(&NetworkId::from_bytes([3; 16]))
                .is_some()
        );
    }

    #[test]
    fn missing_state_file_loads_as_empty_registry() {
        let directory = TestDirectory::new();
        let store = NetworkMembershipStore::new(directory.state_path());
        assert!(store.load().unwrap().is_empty());
    }

    #[test]
    fn restart_preserves_known_network_and_peer_membership_and_trust() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let network_id = NetworkId::from_bytes([3; 16]);
        let member_peer = peer(4);
        let trusted_nonmember = peer(5);

        let mut membership = network(3, "Café Lab", true);
        membership.set_peer_member(member_peer, true);
        membership.trust_peer(member_peer);
        membership.remember_peer(trusted_nonmember);
        membership.trust_peer(trusted_nonmember);

        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        NetworkMembershipStore::new(&path).save(&registry).unwrap();

        let after_restart = NetworkMembershipStore::new(&path).load().unwrap();
        let restored = after_restart.network(&network_id).unwrap();
        assert_eq!(restored.network_name.as_str(), "Café Lab");
        assert_eq!(restored.state, MembershipState::Member);
        assert!(restored.is_peer_member(&member_peer));
        assert!(restored.is_peer_trusted(&member_peer));
        assert!(!restored.is_peer_member(&trusted_nonmember));
        assert!(restored.is_peer_trusted(&trusted_nonmember));
    }

    #[test]
    fn forget_peer_and_forget_network_survive_restart() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let kept_network = NetworkId::from_bytes([1; 16]);
        let forgotten_network = NetworkId::from_bytes([2; 16]);
        let forgotten_peer = peer(7);

        let mut kept = network(1, "Kept", true);
        kept.set_peer_member(forgotten_peer, true);
        kept.trust_peer(forgotten_peer);
        let mut registry = MembershipRegistry::default();
        registry.remember_network(kept);
        registry.remember_network(network(2, "Forgotten", false));

        let store = NetworkMembershipStore::new(&path);
        store.save(&registry).unwrap();
        let mut restored = store.load().unwrap();
        restored
            .network_mut(&kept_network)
            .unwrap()
            .forget_peer(&forgotten_peer);
        restored.forget_network(&forgotten_network);
        store.save(&restored).unwrap();

        let after_restart = NetworkMembershipStore::new(&path).load().unwrap();
        assert!(after_restart.network(&forgotten_network).is_none());
        assert!(
            !after_restart
                .network(&kept_network)
                .unwrap()
                .is_peer_known(&forgotten_peer)
        );
    }

    #[test]
    fn serialization_is_deterministic_across_insertion_order() {
        let first_directory = TestDirectory::new();
        let second_directory = TestDirectory::new();
        let first_path = first_directory.state_path();
        let second_path = second_directory.state_path();

        let mut low = network(1, "Low", true);
        low.trust_peer(peer(9));
        low.trust_peer(peer(2));
        let high = network(8, "High", false);

        let mut first = MembershipRegistry::default();
        first.remember_network(high.clone());
        first.remember_network(low.clone());
        let mut second = MembershipRegistry::default();
        second.remember_network(low);
        second.remember_network(high);

        NetworkMembershipStore::new(&first_path)
            .save(&first)
            .unwrap();
        NetworkMembershipStore::new(&second_path)
            .save(&second)
            .unwrap();
        assert_eq!(
            fs::read_to_string(first_path).unwrap(),
            fs::read_to_string(second_path).unwrap()
        );
    }

    #[test]
    fn transient_membership_state_is_not_persisted() {
        let directory = TestDirectory::new();
        let mut membership = network(1, "Joining", false);
        membership.state = MembershipState::Joining;
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);

        let error = NetworkMembershipStore::new(directory.state_path())
            .save(&registry)
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PersistenceError);
        assert!(!directory.state_path().exists());
    }

    #[test]
    fn synthetic_v1_state_migrates_to_current_without_losing_membership() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let network_id = NetworkId::from_bytes([3; 16]);
        let member_peer = peer(4);
        let trusted_nonmember = peer(5);
        let legacy = format!(
            "BLUEROUTE_MEMBERSHIP_V1\nnetwork\t{network_id}\tmember\t4c6567616379204c6162\npeer\t{network_id}\t{member_peer}\t1\t1\npeer\t{network_id}\t{trusted_nonmember}\t0\t1\n"
        );
        fs::write(&path, legacy).unwrap();

        let store = NetworkMembershipStore::new(&path);
        let migrated = store.load().unwrap();
        let restored = migrated.network(&network_id).unwrap();
        assert_eq!(restored.network_name.as_str(), "Legacy Lab");
        assert_eq!(restored.state, MembershipState::Member);
        assert!(restored.is_peer_member(&member_peer));
        assert!(restored.is_peer_trusted(&member_peer));
        assert!(!restored.is_peer_member(&trusted_nonmember));
        assert!(restored.is_peer_trusted(&trusted_nonmember));

        let rewritten = fs::read_to_string(&path).unwrap();
        assert!(rewritten.starts_with("BLUEROUTE_MEMBERSHIP_V3\n"));
        assert!(!rewritten.contains("BLUEROUTE_MEMBERSHIP_V1"));
        // Joining was never enabled before v3, so a legacy member is a hosted network.
        assert_eq!(restored.role, Some(MembershipRole::Host));
        assert_eq!(NetworkMembershipStore::new(&path).load().unwrap(), migrated);
    }

    #[test]
    fn save_uses_current_membership_schema_version() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let mut registry = MembershipRegistry::default();
        registry.remember_network(network(1, "Current", true));

        NetworkMembershipStore::new(&path).save(&registry).unwrap();
        assert!(
            fs::read_to_string(path)
                .unwrap()
                .starts_with("BLUEROUTE_MEMBERSHIP_V3\n")
        );
    }

    #[test]
    fn missing_legacy_migration_path_is_rejected_without_rewriting_state() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let unsupported = "BLUEROUTE_MEMBERSHIP_V0\n";
        fs::write(&path, unsupported).unwrap();

        let error = NetworkMembershipStore::new(&path).load().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PersistenceError);
        assert_eq!(fs::read_to_string(path).unwrap(), unsupported);
    }

    #[test]
    fn future_schema_is_rejected_without_rewriting_state() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let future = "BLUEROUTE_MEMBERSHIP_V999\n";
        fs::write(&path, future).unwrap();

        let error = NetworkMembershipStore::new(&path).load().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PersistenceError);
        assert_eq!(fs::read_to_string(path).unwrap(), future);
    }

    #[test]
    fn malformed_state_is_rejected_without_quiet_reset() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        fs::write(&path, "BLUEROUTE_MEMBERSHIP_V1\nnot-a-record\n").unwrap();

        let error = NetworkMembershipStore::new(&path).load().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PersistenceError);
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "BLUEROUTE_MEMBERSHIP_V1\nnot-a-record\n"
        );
    }

    #[test]
    fn persisted_state_uses_owner_only_permissions() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let mut registry = MembershipRegistry::default();
        registry.remember_network(network(1, "Private", true));

        let store = NetworkMembershipStore::new(&path);
        store.save(&registry).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, MEMBERSHIP_FILE_MODE);

        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        store.load().unwrap();
        let tightened = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(tightened, MEMBERSHIP_FILE_MODE);
    }

    #[test]
    fn non_regular_state_path_is_rejected() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        fs::create_dir(&path).unwrap();

        let error = NetworkMembershipStore::new(path).load().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PersistenceError);
    }

    #[test]
    fn symlink_membership_path_is_rejected_without_reading_or_replacing_target() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let target = directory.0.join("outside");
        fs::write(&target, "BLUEROUTE_MEMBERSHIP_V2\n").unwrap();
        symlink(&target, &path).unwrap();

        let store = NetworkMembershipStore::new(&path);
        assert_eq!(
            store.load().unwrap_err().kind(),
            ErrorKind::PersistenceError
        );
        let mut registry = MembershipRegistry::default();
        registry.remember_network(network(3, "preserved", true));
        assert_eq!(
            store.save(&registry).unwrap_err().kind(),
            ErrorKind::PersistenceError
        );

        assert_eq!(
            fs::read_to_string(target).unwrap(),
            "BLUEROUTE_MEMBERSHIP_V2\n"
        );
        assert!(fs::symlink_metadata(path).unwrap().file_type().is_symlink());
    }

    fn network_line(id: NetworkId, state: &str, role: Option<&str>) -> String {
        let name = "4c6162"; // "Lab"
        match role {
            Some(role) => format!("network\t{id}\t{state}\t{name}\t{role}\n"),
            None => format!("network\t{id}\t{state}\t{name}\n"),
        }
    }

    #[test]
    fn v2_state_migrates_members_to_host_and_non_members_to_no_role() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let hosted = NetworkId::from_bytes([6; 16]);
        let remembered = NetworkId::from_bytes([7; 16]);
        let v2 = format!(
            "BLUEROUTE_MEMBERSHIP_V2\n{}{}",
            network_line(hosted, "member", None),
            network_line(remembered, "not-member", None)
        );
        fs::write(&path, v2).unwrap();
        let registry = NetworkMembershipStore::new(&path).load().unwrap();
        assert_eq!(
            registry.network(&hosted).unwrap().role,
            Some(MembershipRole::Host)
        );
        assert_eq!(registry.network(&remembered).unwrap().role, None);
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .starts_with("BLUEROUTE_MEMBERSHIP_V3\n")
        );
    }

    #[test]
    fn roles_round_trip_and_an_unknown_member_role_is_preserved_as_unknown() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let mut host = network(1, "Hosted", true);
        host.role = Some(MembershipRole::Host);
        let mut client = network(2, "Joined", true);
        client.role = Some(MembershipRole::Client);
        let unknown = network(3, "Unknown role", true);
        assert_eq!(unknown.state, MembershipState::Member);
        let mut registry = MembershipRegistry::default();
        for membership in [host.clone(), client.clone(), unknown.clone()] {
            registry.remember_network(membership);
        }
        let store = NetworkMembershipStore::new(&path);
        store.save(&registry).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(
            loaded.network(&host.network_id).unwrap().role,
            Some(MembershipRole::Host)
        );
        assert_eq!(
            loaded.network(&client.network_id).unwrap().role,
            Some(MembershipRole::Client)
        );
        // A member with no role stays unknown; nothing silently promotes it to host.
        assert_eq!(loaded.network(&unknown.network_id).unwrap().role, None);
    }

    /// CCF-INTEGRATION-02: the exact bytes of the v3 membership file. This store is
    /// byte-identical to the one in `af56171` and `b5d7b41`, so those daemons read and write
    /// this text; an older reader after a downgrade depends on it, so any change must fail here.
    #[test]
    fn the_v3_format_is_byte_for_byte_what_earlier_daemons_read_and_write() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let mut host = network(1, "Host", true);
        host.role = Some(MembershipRole::Host);
        host.set_peer_member(peer(9), true);
        host.trust_peer(peer(9));
        let mut client = network(2, "Client", true);
        client.role = Some(MembershipRole::Client);
        let unknown = network(3, "Unknown", true);
        let left = network(4, "Left", false);
        let mut registry = MembershipRegistry::default();
        for membership in [host, client, unknown, left] {
            registry.remember_network(membership);
        }
        let id = |value: &str| value.repeat(16);
        let expected = format!(
            "BLUEROUTE_MEMBERSHIP_V3\n\
             network\t{}\tmember\t486f7374\thost\n\
             peer\t{}\t{}\t1\t1\n\
             network\t{}\tmember\t436c69656e74\tclient\n\
             network\t{}\tmember\t556e6b6e6f776e\tnone\n\
             network\t{}\tnot-member\t4c656674\tnone\n",
            id("01"),
            id("01"),
            id("09"),
            id("02"),
            id("03"),
            id("04"),
        );
        let store = NetworkMembershipStore::new(&path);
        store.save(&registry).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        // And the same text, as an earlier daemon left it, reads back as written.
        fs::write(&path, &expected).unwrap();
        let loaded = store.load().unwrap();
        let roles: Vec<_> = loaded.networks().map(|m| (m.state, m.role)).collect();
        assert_eq!(
            roles,
            [
                (MembershipState::Member, Some(MembershipRole::Host)),
                (MembershipState::Member, Some(MembershipRole::Client)),
                (MembershipState::Member, None),
                (MembershipState::NotMember, None),
            ]
        );
        let host = loaded.network(&NetworkId::from_bytes([1; 16])).unwrap();
        assert!(host.is_peer_member(&peer(9)) && host.is_peer_trusted(&peer(9)));
    }

    /// P9-004 D7 (T4a): with the multi-hub schema a hub's uplink is written as v4 and read back;
    /// a registry without an uplink is still written as v3, byte for byte.
    #[test]
    fn the_multi_hub_schema_writes_v4_only_for_an_uplink() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let store = NetworkMembershipStore::new(&path).with_multi_hub_schema(true);
        let mut hub = network(1, "Hub", true);
        hub.role = Some(MembershipRole::Host);
        let mut registry = MembershipRegistry::default();
        registry.remember_network(hub.clone());
        let mut client = network(2, "Client", true);
        client.role = Some(MembershipRole::Client);
        registry.remember_network(client);
        store.save(&registry).unwrap();
        let v3 = fs::read_to_string(&path).unwrap();
        assert!(v3.starts_with("BLUEROUTE_MEMBERSHIP_V3\n"));
        NetworkMembershipStore::new(&path)
            .with_multi_hub_schema(false)
            .save(&registry)
            .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), v3);

        hub.uplink = Some(peer(7));
        registry.remember_network(hub);
        store.save(&registry).unwrap();
        let id = |value: &str| value.repeat(16);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!(
                "BLUEROUTE_MEMBERSHIP_V4\n\
                 network\t{}\tmember\t487562\thost\t{}\n\
                 network\t{}\tmember\t436c69656e74\tclient\tnone\n",
                id("01"),
                id("07"),
                id("02"),
            )
        );
        let loaded = store.load().unwrap();
        assert_eq!(loaded, registry);
        // Loading v4 does not rewrite it.
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .starts_with("BLUEROUTE_MEMBERSHIP_V4\n")
        );
    }

    /// Off (every build but `experimental-join`), v4 is refused like a future schema: never read
    /// with its uplink ignored, never rewritten as v3, and an uplink is never saved.
    #[test]
    fn without_the_multi_hub_schema_v4_and_uplinks_are_refused() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let mut hub = network(1, "Hub", true);
        hub.role = Some(MembershipRole::Host);
        hub.uplink = Some(peer(7));
        let mut registry = MembershipRegistry::default();
        registry.remember_network(hub);
        let off = NetworkMembershipStore::new(&path).with_multi_hub_schema(false);
        assert_eq!(
            off.save(&registry).unwrap_err().kind(),
            ErrorKind::PersistenceError
        );
        assert!(!path.exists());
        NetworkMembershipStore::new(&path)
            .with_multi_hub_schema(true)
            .save(&registry)
            .unwrap();
        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(off.load().unwrap_err().kind(), ErrorKind::PersistenceError);
        assert_eq!(fs::read_to_string(&path).unwrap(), written);
        // The default store follows the build: off unless the feature is on.
        assert_eq!(
            NetworkMembershipStore::new(&path).load().is_ok(),
            cfg!(feature = "multi-hub-schema")
        );
    }

    #[test]
    fn an_uplink_needs_a_hosting_member_and_a_valid_id() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let store = NetworkMembershipStore::new(&path).with_multi_hub_schema(true);
        let id = NetworkId::from_bytes([8; 16]);
        let hub = "07".repeat(16);
        for body in [
            format!(
                "{}\t{hub}\n",
                network_line(id, "member", Some("client")).trim_end()
            ),
            format!(
                "{}\t{hub}\n",
                network_line(id, "member", Some("none")).trim_end()
            ),
            format!(
                "{}\t{hub}\n",
                network_line(id, "not-member", Some("none")).trim_end()
            ),
            format!(
                "{}\t{}\n",
                network_line(id, "member", Some("host")).trim_end(),
                "00".repeat(16)
            ),
            format!(
                "{}\tparent\n",
                network_line(id, "member", Some("host")).trim_end()
            ),
            // v4 records need the field; v3 records must not have it.
            network_line(id, "member", Some("host")),
        ] {
            fs::write(&path, format!("BLUEROUTE_MEMBERSHIP_V4\n{body}")).unwrap();
            assert_eq!(
                store.load().unwrap_err().kind(),
                ErrorKind::PersistenceError,
                "{body:?}"
            );
        }
        fs::write(
            &path,
            format!(
                "BLUEROUTE_MEMBERSHIP_V3\n{}\t{hub}\n",
                network_line(id, "member", Some("host")).trim_end()
            ),
        )
        .unwrap();
        assert!(store.load().is_err());
        // Saving an uplink on a client is refused too.
        let mut client = network(9, "Client", true);
        client.role = Some(MembershipRole::Client);
        client.uplink = Some(peer(7));
        let mut registry = MembershipRegistry::default();
        registry.remember_network(client);
        assert!(store.save(&registry).is_err());
    }

    #[test]
    fn a_role_on_a_non_member_or_an_invalid_role_is_rejected() {
        let directory = TestDirectory::new();
        let path = directory.state_path();
        let id = NetworkId::from_bytes([8; 16]);
        for body in [
            network_line(id, "not-member", Some("host")),
            network_line(id, "member", Some("admin")),
            network_line(id, "member", Some("")),
            format!(
                "{}\tx\n",
                network_line(id, "member", Some("host")).trim_end()
            ),
        ] {
            fs::write(&path, format!("BLUEROUTE_MEMBERSHIP_V3\n{body}")).unwrap();
            assert_eq!(
                NetworkMembershipStore::new(&path)
                    .load()
                    .unwrap_err()
                    .kind(),
                ErrorKind::PersistenceError,
                "{body:?}"
            );
        }
        // Saving a role on a non-member is refused too.
        let mut bad = network(9, "Bad", false);
        bad.role = Some(MembershipRole::Host);
        let mut registry = MembershipRegistry::default();
        registry.remember_network(bad);
        assert!(
            NetworkMembershipStore::new(directory.state_path())
                .save(&registry)
                .is_err()
        );
    }
}
