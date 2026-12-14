//! Support bundle redaction (P13-009). A bundle is the daemon's read-only answers (status,
//! diagnostics, networks, devices, a joined client's link) as JSON, with everything that
//! identifies a person, a computer or a key replaced by a placeholder before it is written.
//!
//! The daemon API never returns private keys or secret-store contents, so what is redacted is
//! identifying data:
//!
//! - node and network IDs (32 hex digits) and every 8-digit prefix of one, which default device
//!   names and interface names contain, become `id-N`;
//! - key fingerprints (64 hex digits) become `key-N`;
//! - Bluetooth/MAC addresses, with `:`, `_` or `-` separators (as in BlueZ object paths, six or
//!   more pairs, so an EUI-64 goes whole) or without (as in `enx…` interface names), become
//!   `mac-N`; a 12-digit run after `-g` is a `git describe` hash in a version and is kept;
//! - display names (the `name` of any record that also has an `id`) become `name-N`, and so does
//!   every later appearance of that name in any other text, such as an error message. Names
//!   shorter than three characters are replaced only in their own field: replacing them in all
//!   text would destroy it.
//!
//! Typed identifiers (IDs, keys, addresses) are matched whole before display names, so a name
//! that equals the start of one cannot leave the rest visible (BR-04).
//!
//! The same value always gets the same placeholder within one bundle, so the structure stays
//! readable. Versions, health, capabilities and the IP addresses on BlueRoute's own interfaces
//! are kept: diagnosing a problem needs them.
use std::collections::BTreeMap;

use serde_json::Value;

/// The bundle format, written as `format` at the top of every bundle.
pub const SUPPORT_BUNDLE_FORMAT: &str = "blueroute-support-bundle/1";

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Kind {
    Id,
    Key,
    Mac,
    Name,
}

impl Kind {
    fn prefix(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Key => "key",
            Self::Mac => "mac",
            Self::Name => "name",
        }
    }
}

#[derive(Default)]
struct Pseudonyms {
    /// Canonical (lowercase, separator-free) value → placeholder.
    known: BTreeMap<(Kind, String), String>,
    next: BTreeMap<Kind, usize>,
    /// Display names to find in free text, longest first, with their placeholders.
    free_text_names: Vec<(String, String)>,
}

impl Pseudonyms {
    fn get(&mut self, kind: Kind, canonical: String) -> String {
        if let Some(placeholder) = self.known.get(&(kind, canonical.clone())) {
            return placeholder.clone();
        }
        let next = self.next.entry(kind).or_insert(0);
        *next += 1;
        let placeholder = format!("{}-{}", kind.prefix(), next);
        self.known.insert((kind, canonical), placeholder.clone());
        placeholder
    }

    /// The placeholder of a known ID that starts with this 8-digit prefix.
    fn id_with_prefix(&self, prefix: &str) -> Option<String> {
        self.known
            .iter()
            .find(|((kind, value), _)| *kind == Kind::Id && value.starts_with(prefix))
            .map(|(_, placeholder)| placeholder.clone())
    }
}

/// Replace every identifying value in `bundle`, in place.
pub fn redact(bundle: &mut Value) {
    let mut names = Pseudonyms::default();
    // First pass: learn every full ID, so their 8-digit prefixes in names can be matched, and
    // every display name, so it is found in any text, wherever it appears.
    collect_ids(bundle, &mut names);
    let mut display = Vec::new();
    collect_names(bundle, &mut display);
    for name in display {
        let placeholder = names.get(Kind::Name, name.clone());
        if name.chars().count() >= MIN_FREE_TEXT_NAME
            && !names
                .free_text_names
                .iter()
                .any(|(known, _)| *known == name)
        {
            names.free_text_names.push((name, placeholder));
        }
    }
    names
        .free_text_names
        .sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    redact_value(bundle, &mut names);
}

/// Shorter display names are replaced only in their own field.
const MIN_FREE_TEXT_NAME: usize = 3;

fn collect_names(value: &Value, names: &mut Vec<String>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| collect_names(item, names)),
        Value::Object(map) => {
            if map.contains_key("id")
                && let Some(Value::String(name)) = map.get("name")
            {
                names.push(name.clone());
            }
            map.values().for_each(|item| collect_names(item, names));
        }
        _ => {}
    }
}

fn collect_ids(value: &Value, names: &mut Pseudonyms) {
    match value {
        Value::String(text) => {
            for run in hex_runs(text) {
                if run.len() == 32 {
                    names.get(Kind::Id, run.to_ascii_lowercase());
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect_ids(item, names)),
        Value::Object(map) => map.values().for_each(|item| collect_ids(item, names)),
        _ => {}
    }
}

fn redact_value(value: &mut Value, names: &mut Pseudonyms) {
    match value {
        Value::String(text) => *text = redact_text(text, names),
        Value::Array(items) => items.iter_mut().for_each(|item| redact_value(item, names)),
        Value::Object(map) => {
            // A record with an ID carries a display name chosen by a person.
            let named_record = map.contains_key("id");
            for (key, item) in map.iter_mut() {
                match item {
                    Value::String(text) if named_record && key == "name" => {
                        *text = names.get(Kind::Name, text.clone());
                    }
                    _ => redact_value(item, names),
                }
            }
        }
        _ => {}
    }
}

/// Maximal runs of ASCII hex digits.
fn hex_runs(text: &str) -> Vec<&str> {
    let mut runs = Vec::new();
    let mut start = None;
    for (index, ch) in text.char_indices() {
        match (ch.is_ascii_hexdigit(), start) {
            (true, None) => start = Some(index),
            (false, Some(begin)) => {
                runs.push(&text[begin..index]);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(begin) = start {
        runs.push(&text[begin..]);
    }
    runs
}

/// A hardware address with separators starting at `index`: six or more hex pairs joined by one
/// of `:_-` (a MAC, or an EUI-64 taken whole). Returns its byte length.
fn separated_mac_at(bytes: &[u8], index: usize) -> Option<usize> {
    let pair_at = |at: usize| {
        bytes
            .get(at..at + 2)
            .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
    };
    // Not the middle of a longer hex sequence.
    if (index > 0 && bytes[index - 1].is_ascii_hexdigit()) || !pair_at(index) {
        return None;
    }
    let separator = *bytes.get(index + 2)?;
    if !matches!(separator, b':' | b'_' | b'-') {
        return None;
    }
    let mut pairs = 1;
    let mut end = index + 2;
    while bytes.get(end) == Some(&separator) && pair_at(end + 1) {
        pairs += 1;
        end += 3;
    }
    let after_ok = bytes.get(end).is_none_or(|next| !next.is_ascii_hexdigit());
    (pairs >= 6 && after_ok).then_some(end - index)
}

fn redact_text(text: &str, names: &mut Pseudonyms) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < bytes.len() {
        // Typed identifiers are matched whole before any display name, so a name that equals the
        // start of an ID, key or address cannot consume part of it and leave the rest visible.
        if let Some(length) = separated_mac_at(bytes, index) {
            let canonical: String = text[index..index + length]
                .chars()
                .filter(char::is_ascii_hexdigit)
                .map(|ch| ch.to_ascii_lowercase())
                .collect();
            out.push_str(&names.get(Kind::Mac, canonical));
            index += length;
            continue;
        }
        let run_end = if bytes[index].is_ascii_hexdigit() {
            bytes[index..]
                .iter()
                .position(|byte| !byte.is_ascii_hexdigit())
                .map_or(bytes.len(), |offset| index + offset)
        } else {
            index
        };
        if run_end > index {
            let run = &text[index..run_end];
            let lower = run.to_ascii_lowercase();
            let replacement = match run.len() {
                64 => Some(names.get(Kind::Key, lower)),
                32 => Some(names.get(Kind::Id, lower)),
                // `-g<12 hex>` is a `git describe` hash in a version, not an address.
                12 if index >= 2 && &bytes[index - 2..index] == b"-g" => None,
                12 => Some(names.get(Kind::Mac, lower)),
                8 => names.id_with_prefix(&lower),
                _ => None,
            };
            if let Some(placeholder) = replacement {
                out.push_str(&placeholder);
                index = run_end;
                continue;
            }
        }
        if let Some((name, placeholder)) = names
            .free_text_names
            .iter()
            .find(|(name, _)| text[index..].starts_with(name.as_str()))
        {
            out.push_str(placeholder);
            index += name.len();
            continue;
        }
        if run_end > index {
            out.push_str(&text[index..run_end]);
            index = run_end;
            continue;
        }
        // Copy one whole character.
        let ch_len = text[index..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&text[index..index + ch_len]);
        index += ch_len;
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const NODE: &str = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
    const PEER: &str = "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
    const NETWORK: &str = "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3";
    const KEY: &str = "d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4";

    /// Every field the daemon's read-only answers carry that identifies someone, as observed on
    /// a live host with a joined client (2026-12-11), plus free-text reasons that embed them.
    fn sample() -> Value {
        json!({
            "status": {"local_node": NODE, "current_network": NETWORK, "health": "healthy"},
            "diagnostics": {
                "current_network": NETWORK,
                "local_control_tls_spki_sha256": KEY,
                "system": {
                    "daemon_version": "0.1.0", "kernel_release": "6.12.118+deb13-amd64",
                    "bluez_version": "5.82",
                    "adapters": [{"id": "/org/bluez/hci0", "powered": true,
                                  "address": "02:00:00:00:00:02", "driver": "btusb"}]
                },
                "interfaces": [
                    {"name": "brb-c3c3c3c3", "addresses": ["10.201.118.1/24"]},
                    {"name": "enx020000000001", "addresses": ["10.201.118.2/24"]}
                ],
                "authenticated_control_peers": [PEER],
                "routes": [],
                "recent_link_transitions": [
                    {"timestamp_unix_ms": 1_700_000_000_000_u64, "peer": PEER, "state": "active"}
                ],
                "proposed_topology": {
                    "inputs_digest": "ab".repeat(32),
                    "reporting": [NODE, PEER], "hubs": [NODE],
                    "links": [{"hub": NODE, "client": PEER}], "uplinks": [],
                    "unserved": [], "partitions": [[NODE, PEER]]
                },
                "topology": {
                    "nodes": [
                        {"id": NODE, "name": "home-pc", "reachability": "local"},
                        {"id": PEER, "name": "Device b2b2b2b2", "reachability": "direct_link"}
                    ],
                    "links": [{"id": format!("control:{NODE}-{PEER}"), "left": NODE,
                               "right": PEER, "state": "active", "health": "healthy"}]
                },
                "recent_errors": [{"operation": "join",
                    "message": "failed at /org/bluez/hci0/dev_02_00_00_00_00_02"}]
            },
            "networks": [{"id": NETWORK, "name": "Alex's lab", "member_count": 1}],
            "nodes": [
                {"id": NODE, "name": "home-pc", "reachability": "local"},
                {"id": PEER, "name": "Device b2b2b2b2", "reachability": "direct_link"}
            ],
            "client_link": {"type": "needs_attention",
                "data": {"reason": format!("host {PEER} key {KEY} not confirmed")}},
            "unavailable": {"node_list": "could not reach home-pc on network 'Alex's lab'"}
        })
    }

    #[test]
    fn every_known_identifying_field_is_replaced() {
        let mut bundle = sample();
        redact(&mut bundle);
        let text = bundle.to_string();
        for secret in [
            NODE,
            PEER,
            NETWORK,
            KEY,
            "a1a1a1a1",
            "b2b2b2b2",
            "c3c3c3c3",
            "02:00:00:00:00:02",
            "02_00_00_00_00_02",
            "020000000001",
            "Alex's lab",
            "home-pc",
        ] {
            assert!(!text.contains(secret), "{secret} survived: {text}");
        }
    }

    #[test]
    fn the_same_value_gets_the_same_placeholder_and_useful_detail_is_kept() {
        let mut bundle = sample();
        redact(&mut bundle);
        let id_of = |pointer: &str| {
            bundle
                .pointer(pointer)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        };
        let network = id_of("/status/current_network");
        assert!(network.starts_with("id-"));
        assert_eq!(id_of("/diagnostics/current_network"), network);
        assert_eq!(id_of("/networks/0/id"), network);
        assert_eq!(
            id_of("/diagnostics/interfaces/0/name"),
            format!("brb-{network}")
        );
        let peer = id_of("/nodes/1/id");
        let name = id_of("/nodes/1/name");
        assert!(
            name.starts_with("name-") && name != id_of("/nodes/0/name"),
            "{name}"
        );
        assert_eq!(id_of("/diagnostics/authenticated_control_peers/0"), peer);
        assert_eq!(id_of("/diagnostics/recent_link_transitions/0/peer"), peer);
        // API 1.12: the proposed plan's IDs get the same placeholders, its digest a key one.
        assert_eq!(id_of("/diagnostics/proposed_topology/links/0/client"), peer);
        assert_eq!(id_of("/diagnostics/proposed_topology/partitions/0/1"), peer);
        assert!(
            id_of("/diagnostics/proposed_topology/inputs_digest").starts_with("key-"),
            "the inputs digest is redacted"
        );
        // The topology uses the same placeholders, including inside a link's id.
        let node = id_of("/nodes/0/id");
        assert_eq!(id_of("/diagnostics/topology/nodes/1/id"), peer);
        assert_eq!(id_of("/diagnostics/topology/nodes/1/name"), name);
        assert_eq!(
            id_of("/diagnostics/topology/links/0/id"),
            format!("control:{node}-{peer}")
        );
        // A BlueZ path and the adapter's own address are the same MAC.
        let mac = id_of("/diagnostics/system/adapters/0/address");
        assert!(id_of("/diagnostics/recent_errors/0/message").ends_with(&format!("dev_{mac}")));
        let reason = id_of("/client_link/data/reason");
        assert_eq!(reason, format!("host {peer} key key-1 not confirmed"));
        // Kept: versions, kernel, health, adapter path, IP addresses, the interface kind.
        assert_eq!(
            id_of("/diagnostics/system/kernel_release"),
            "6.12.118+deb13-amd64"
        );
        assert_eq!(
            id_of("/diagnostics/system/adapters/0/id"),
            "/org/bluez/hci0"
        );
        assert_eq!(
            id_of("/diagnostics/interfaces/1/addresses/0"),
            "10.201.118.2/24"
        );
        assert!(id_of("/diagnostics/interfaces/1/name").starts_with("enxmac-"));
        assert_eq!(id_of("/status/health"), "healthy");
    }

    #[test]
    fn hex_that_is_not_an_identifier_is_left_alone() {
        let mut names = Pseudonyms::default();
        assert_eq!(
            redact_text("btusb 5.82 deadbeef abc", &mut names),
            "btusb 5.82 deadbeef abc"
        );
        // A MAC-shaped run inside a longer hex sequence is not a MAC.
        assert_eq!(
            redact_text("0102:00:00:00:00:02", &mut names),
            "0102:00:00:00:00:02"
        );
        assert_eq!(redact_text("ünïcode ✓", &mut names), "ünïcode ✓");
        // A version's `git describe` hash is not an address.
        assert_eq!(
            redact_text("6.13.0-rc1-g0123456789ab", &mut names),
            "6.13.0-rc1-g0123456789ab"
        );
    }

    #[test]
    fn a_long_separated_address_goes_whole() {
        let mut names = Pseudonyms::default();
        assert_eq!(
            redact_text("eui 00:11:22:33:44:55:66:77.", &mut names),
            "eui mac-1."
        );
        assert_eq!(redact_text("02_00_00_00_00_02", &mut names), "mac-2");
        // Five pairs are not an address.
        assert_eq!(redact_text("00:11:22:33:44", &mut names), "00:11:22:33:44");
    }

    #[test]
    fn a_display_name_is_replaced_in_free_text_too() {
        let mut bundle = sample();
        redact(&mut bundle);
        let network = bundle["networks"][0]["name"].as_str().unwrap().to_owned();
        let node = bundle["nodes"][0]["name"].as_str().unwrap().to_owned();
        assert_eq!(
            bundle["unavailable"]["node_list"],
            format!("could not reach {node} on network '{network}'")
        );
    }

    #[test]
    fn a_name_that_is_an_identifier_prefix_cannot_leave_a_suffix_visible() {
        // BR-04: a valid display name equal to the start of a NodeId used to consume that
        // prefix before the whole ID was matched, leaving the rest of the ID in the clear.
        let mut bundle = json!({
            "nodes": [{"id": NODE, "name": &NODE[..12]}],
            "status": {"local_node": NODE},
            "unavailable": {"x": format!("node {NODE} ({}) is gone", &NODE[..12])}
        });
        redact(&mut bundle);
        let text = bundle.to_string();
        for leak in [&NODE[..8], &NODE[8..], &NODE[12..], &NODE[20..]] {
            assert!(!text.contains(leak), "{leak} survived: {text}");
        }
        assert_eq!(bundle["status"]["local_node"], bundle["nodes"][0]["id"]);
        let id = bundle["status"]["local_node"].as_str().unwrap();
        assert!(
            bundle["unavailable"]["x"]
                .as_str()
                .unwrap()
                .starts_with(&format!("node {id} ("))
        );
    }

    #[test]
    fn names_that_match_key_or_mac_prefixes_cannot_leave_a_suffix_visible() {
        let mac = "02:00:00:00:00:02";
        let mut bundle = json!({
            "nodes": [
                {"id": NODE, "name": "d4d4d4d4d4d4"},
                {"id": PEER, "name": "02:00:00:00"},
                {"id": NETWORK, "name": "c3c3c3c3"}
            ],
            "unavailable": {
                "key": format!("key {KEY}"),
                "mac": format!("adapter {mac} and dev_02_00_00_00_00_02 and {}", "02:00:00:00"),
                "eui": "eui 02:00:00:00:00:02:66:77 end",
                "network": format!("net {NETWORK} / brb-{}", &NETWORK[..8]),
                "version": "bluez 5.82 kernel 6.12.118+deb13-amd64 v1.2.3-g0123456789ab"
            }
        });
        redact(&mut bundle);
        let text = bundle.to_string();
        for leak in [
            &KEY[12..],
            &KEY[..20],
            "AB:74",
            "AB_74",
            "66:77",
            &NETWORK[8..],
            &NETWORK[..8],
        ] {
            assert!(!text.contains(leak), "{leak} survived: {text}");
        }
        // Ordinary diagnostic detail is kept.
        assert_eq!(
            bundle["unavailable"]["version"],
            "bluez 5.82 kernel 6.12.118+deb13-amd64 v1.2.3-g0123456789ab"
        );
        assert!(
            bundle["unavailable"]["key"]
                .as_str()
                .unwrap()
                .starts_with("key key-")
        );
    }

    #[test]
    fn a_name_inside_ordinary_text_is_still_replaced_beside_identifiers() {
        let mut bundle = json!({
            "nodes": [{"id": NODE, "name": "home-pc"}],
            "unavailable": {"x": format!("home-pc saw {NODE} and home-pc-2")}
        });
        redact(&mut bundle);
        let id = bundle["nodes"][0]["id"].as_str().unwrap();
        assert_eq!(
            bundle["unavailable"]["x"],
            format!("name-1 saw {id} and name-1-2")
        );
    }

    #[test]
    fn a_very_short_name_is_replaced_only_in_its_own_field() {
        let mut bundle = json!({
            "nodes": [{"id": NODE, "name": "ab"}],
            "unavailable": {"x": "table abc"}
        });
        redact(&mut bundle);
        assert_eq!(bundle["nodes"][0]["name"], "name-1");
        assert_eq!(bundle["unavailable"]["x"], "table abc");
    }
}
