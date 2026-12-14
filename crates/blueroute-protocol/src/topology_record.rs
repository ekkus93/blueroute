//! Origin-signed topology records (P8-005 S1, P9-004 T2).
//!
//! A [`LinkState`](LinkStateBody) record says what one member can host, which members it can
//! reach by radio and how well, and which links it has. A [`MemberVouch`](MemberVouchBody) says
//! that a host approved a member's key, and whether it approved the member as a router. Each record
//! is signed by its origin's control key and relayed unchanged, so a relay cannot invent or alter
//! one (P8-005 D3).
//!
//! On the wire (T5a) both records travel as `ControlMessage::LinkState` and `MemberVouch`; the
//! frame decoder checks their form only. This module defines the strict encoding, validation,
//! signing and verification. Cryptography stays behind [`RecordSigner`] and
//! [`RecordVerifier`], which the daemon implements with its control TLS key.
//!
//! Canonical form: entry lists are sorted by peer with no duplicates, keys and signatures are
//! lowercase hex, and the signed message is a domain tag followed by the JSON encoding of the
//! body. Decoding accepts only canonical records, so re-encoding a decoded body reproduces exactly
//! the bytes its signer signed.
use std::fmt;

use blueroute_core::{
    CandidateLink, IpPrefix, LinkHealth, LinkQuality, MemberReport, MemberVouch, NetworkId,
    NodeCapabilities, NodeId, PowerState, SegmentId, normalized_ipv4_prefix, reported,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::peer_pin::SpkiSha256;

/// Signed-message prefix for a link-state body (version 1).
pub const LINK_STATE_DOMAIN: &[u8] = b"blueroute/link-state/v1\0";
/// Signed-message prefix for a member vouch body (version 1).
pub const MEMBER_VOUCH_DOMAIN: &[u8] = b"blueroute/member-vouch/v1\0";
/// Most links or candidates one record may list.
pub const MAX_RECORD_ENTRIES: usize = 32;
/// Longest lifetime a record may claim; it must be refreshed before then.
pub const MAX_RECORD_LIFETIME_SECONDS: u16 = 120;
/// Largest DER SubjectPublicKeyInfo accepted as a signer key.
pub const MAX_SIGNER_KEY_BYTES: usize = 512;
/// Largest signature accepted.
pub const MAX_SIGNATURE_BYTES: usize = 160;
/// Largest encoded record accepted, checked before parsing.
pub const MAX_RECORD_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordError {
    Oversize,
    Malformed,
    Invalid(&'static str),
    WrongNetwork,
    UnknownSigner,
    BadSignature,
    Signing,
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Oversize => f.write_str("topology record is too large"),
            Self::Malformed => f.write_str("topology record is malformed"),
            Self::Invalid(reason) => write!(f, "invalid topology record: {reason}"),
            Self::WrongNetwork => f.write_str("topology record is for another network"),
            Self::UnknownSigner => f.write_str("topology record signer key is not pinned"),
            Self::BadSignature => f.write_str("topology record signature does not verify"),
            Self::Signing => f.write_str("topology record could not be signed"),
        }
    }
}

impl std::error::Error for RecordError {}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HostedSegment {
    pub segment: SegmentId,
    pub prefix: IpPrefix,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordLink {
    pub peer: NodeId,
    pub segment: SegmentId,
    pub health: LinkHealth,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordCandidate {
    pub peer: NodeId,
    pub path_cost: u32,
    pub quality: Option<u8>,
    pub stable: bool,
}

/// The capability claims topology planning uses (P9-004 D2). Absent means unknown, never yes.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordCapabilities {
    pub adapter_usable: Option<bool>,
    pub nap: Option<bool>,
    pub panu: Option<bool>,
    pub routing: Option<bool>,
    pub ceiling: Option<u16>,
    pub power: Option<PowerState>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LinkStateBody {
    pub network: NetworkId,
    pub origin: NodeId,
    /// Strictly increasing per origin, across restarts.
    pub sequence: u64,
    pub expires_in_seconds: u16,
    pub capabilities: RecordCapabilities,
    pub hosted_segment: Option<HostedSegment>,
    /// The hub this node is attached to as a PANU client.
    pub uplink: Option<NodeId>,
    /// Links this node has, sorted by peer.
    pub links: Vec<RecordLink>,
    /// Members this node can reach by radio, with locally measured metrics, sorted by peer.
    pub candidates: Vec<RecordCandidate>,
    /// The Bluetooth address of this node's adapter, as 12 lowercase hex digits (P9-004 T6d2):
    /// where a member assigned to this hub connects. A locator hint only, like an
    /// advertisement: the connection is authenticated afterwards by pinned TLS. Omitted when
    /// unknown, so a record without it encodes exactly as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio_address: Option<String>,
}

impl LinkStateBody {
    /// The radio address hint, decoded. Validation already refused a malformed one.
    pub fn radio_address(&self) -> Result<Option<[u8; 6]>, RecordError> {
        self.radio_address
            .as_deref()
            .map(decode_radio_address)
            .transpose()
    }
}

/// The canonical text of a radio address hint.
pub fn encode_radio_address(address: [u8; 6]) -> String {
    to_hex(&address)
}

/// A radio address hint must be a unicast, non-zero, non-broadcast 48-bit address in canonical
/// form.
fn decode_radio_address(text: &str) -> Result<[u8; 6], RecordError> {
    let bytes = from_hex(text, 6)?;
    let address: [u8; 6] = bytes
        .try_into()
        .map_err(|_| RecordError::Invalid("radio address is not 6 bytes"))?;
    if address == [0; 6] || address == [0xff; 6] || address[0] & 1 == 1 {
        return Err(RecordError::Invalid(
            "radio address is not a unicast address",
        ));
    }
    Ok(address)
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MemberVouchBody {
    pub network: NetworkId,
    /// The host that approved the member and signs this record.
    pub voucher: NodeId,
    pub member: NodeId,
    /// The member's control key digest, as the voucher pinned it (lowercase hex).
    pub member_key: String,
    pub sequence: u64,
    pub expires_in_seconds: u16,
    /// The voucher also approved the member as a router (P8-005 D5, P9-004 answer 4).
    pub router: bool,
    /// The voucher withdraws an earlier vouch for this member.
    pub withdrawn: bool,
}

/// A body that can be signed: its domain tag, the network and signer it names, and its rules.
pub trait RecordBody: Serialize + DeserializeOwned + Clone {
    const DOMAIN: &'static [u8];
    fn network(&self) -> NetworkId;
    fn signer(&self) -> NodeId;
    fn validate(&self) -> Result<(), RecordError>;
}

fn zero_node(node: NodeId) -> bool {
    node.as_bytes().iter().all(|byte| *byte == 0)
}

fn zero_segment(segment: SegmentId) -> bool {
    segment.as_bytes().iter().all(|byte| *byte == 0)
}

fn common(
    network: NetworkId,
    signer: NodeId,
    sequence: u64,
    expires_in_seconds: u16,
) -> Result<(), RecordError> {
    if network.as_bytes().iter().all(|byte| *byte == 0) || zero_node(signer) {
        return Err(RecordError::Invalid("zero network or signer"));
    }
    if sequence == 0 {
        return Err(RecordError::Invalid("zero sequence"));
    }
    if expires_in_seconds == 0 || expires_in_seconds > MAX_RECORD_LIFETIME_SECONDS {
        return Err(RecordError::Invalid("lifetime out of range"));
    }
    Ok(())
}

/// Entries sorted strictly by peer: no duplicates, and one canonical order.
fn sorted_peers(
    peers: impl Iterator<Item = NodeId>,
    origin: NodeId,
    count: usize,
) -> Result<(), RecordError> {
    if count > MAX_RECORD_ENTRIES {
        return Err(RecordError::Invalid("too many entries"));
    }
    let mut previous: Option<NodeId> = None;
    for peer in peers {
        if zero_node(peer) || peer == origin {
            return Err(RecordError::Invalid("zero or self peer"));
        }
        if previous.is_some_and(|previous| previous >= peer) {
            return Err(RecordError::Invalid(
                "entries not sorted by peer or duplicated",
            ));
        }
        previous = Some(peer);
    }
    Ok(())
}

impl RecordBody for LinkStateBody {
    const DOMAIN: &'static [u8] = LINK_STATE_DOMAIN;

    fn network(&self) -> NetworkId {
        self.network
    }

    fn signer(&self) -> NodeId {
        self.origin
    }

    fn validate(&self) -> Result<(), RecordError> {
        common(
            self.network,
            self.origin,
            self.sequence,
            self.expires_in_seconds,
        )?;
        if self.capabilities.ceiling == Some(0) {
            return Err(RecordError::Invalid("zero ceiling"));
        }
        if matches!(self.capabilities.power, Some(PowerState::Battery { percent }) if percent > 100)
        {
            return Err(RecordError::Invalid("battery percentage exceeds 100"));
        }
        if let Some(hosted) = self.hosted_segment
            && (zero_segment(hosted.segment)
                || normalized_ipv4_prefix(hosted.prefix).ok() != Some(hosted.prefix))
        {
            return Err(RecordError::Invalid(
                "hosted segment is not a canonical IPv4 prefix",
            ));
        }
        if self
            .uplink
            .is_some_and(|hub| zero_node(hub) || hub == self.origin)
        {
            return Err(RecordError::Invalid("zero or self uplink"));
        }
        self.radio_address()?;
        sorted_peers(
            self.links.iter().map(|link| link.peer),
            self.origin,
            self.links.len(),
        )?;
        if self.links.iter().any(|link| zero_segment(link.segment)) {
            return Err(RecordError::Invalid("zero link segment"));
        }
        sorted_peers(
            self.candidates.iter().map(|candidate| candidate.peer),
            self.origin,
            self.candidates.len(),
        )?;
        if self
            .candidates
            .iter()
            .any(|candidate| candidate.path_cost == 0 || candidate.quality.is_some_and(|q| q > 100))
        {
            return Err(RecordError::Invalid("invalid candidate metric"));
        }
        Ok(())
    }
}

impl MemberVouchBody {
    /// The vouched key digest. Valid bodies always have one.
    pub fn member_key(&self) -> Result<SpkiSha256, RecordError> {
        SpkiSha256::parse_canonical_hex(&self.member_key)
            .map_err(|_| RecordError::Invalid("member key is not a canonical digest"))
    }
}

impl RecordBody for MemberVouchBody {
    const DOMAIN: &'static [u8] = MEMBER_VOUCH_DOMAIN;

    fn network(&self) -> NetworkId {
        self.network
    }

    fn signer(&self) -> NodeId {
        self.voucher
    }

    fn validate(&self) -> Result<(), RecordError> {
        common(
            self.network,
            self.voucher,
            self.sequence,
            self.expires_in_seconds,
        )?;
        if zero_node(self.member) || self.member == self.voucher {
            return Err(RecordError::Invalid("zero or self member"));
        }
        self.member_key()?;
        Ok(())
    }
}

/// A record as it travels: the body, the signer's DER SubjectPublicKeyInfo and the signature,
/// both lowercase hex.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedRecord<B> {
    pub body: B,
    pub signer_key: String,
    pub signature: String,
}

pub type SignedLinkState = SignedRecord<LinkStateBody>;
pub type SignedMemberVouch = SignedRecord<MemberVouchBody>;

/// Signs with the local control key. The daemon implements it; a signer never exposes its key.
pub trait RecordSigner {
    /// This node's DER SubjectPublicKeyInfo, whose digest peers have pinned.
    fn signer_key(&self) -> Vec<u8>;
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, RecordError>;
}

/// Checks a signature and digests a key. Implementations must use audited cryptography.
pub trait RecordVerifier {
    /// The SHA-256 digest of a DER SubjectPublicKeyInfo, or `None` if it is not a supported key.
    fn key_digest(&self, signer_key: &[u8]) -> Option<SpkiSha256>;
    fn verify(&self, signer_key: &[u8], message: &[u8], signature: &[u8]) -> bool;
}

/// A record whose signature verified against the key pinned for its signer. Only
/// [`verify_record`] makes one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Verified<B> {
    body: B,
    signer_key: SpkiSha256,
}

impl<B> Verified<B> {
    pub fn body(&self) -> &B {
        &self.body
    }

    /// The key digest the signature verified against.
    pub const fn signer_key(&self) -> SpkiSha256 {
        self.signer_key
    }

    pub fn into_body(self) -> B {
        self.body
    }
}

fn expiry(received_at_ms: u64, seconds: u16) -> u64 {
    received_at_ms.saturating_add(u64::from(seconds) * 1_000)
}

impl Verified<LinkStateBody> {
    /// The record in domain terms, expiring `expires_in_seconds` after `received_at_ms` by the
    /// local clock (T3). Capability claims are marked as reported by the network.
    pub fn into_member_report(self, received_at_ms: u64) -> MemberReport {
        let body = self.body;
        let claims = body.capabilities;
        MemberReport {
            origin: body.origin,
            sequence: body.sequence,
            expires_at_ms: expiry(received_at_ms, body.expires_in_seconds),
            capabilities: NodeCapabilities {
                adapter_usable: reported(claims.adapter_usable),
                nap: reported(claims.nap),
                panu: reported(claims.panu),
                routing: reported(claims.routing),
                connection_policy_ceiling: reported(claims.ceiling),
                power_state: reported(claims.power),
                ..NodeCapabilities::default()
            },
            hosted_segment: body
                .hosted_segment
                .map(|hosted| (hosted.segment, hosted.prefix)),
            uplink: body.uplink,
            links: body
                .links
                .into_iter()
                .map(|link| (link.peer, (link.segment, link.health)))
                .collect(),
            candidates: body
                .candidates
                .into_iter()
                .map(|candidate| {
                    (
                        candidate.peer,
                        CandidateLink {
                            path_cost: candidate.path_cost,
                            quality: candidate.quality.map(LinkQuality::new),
                            stable: candidate.stable,
                        },
                    )
                })
                .collect(),
        }
    }
}

impl Verified<MemberVouchBody> {
    /// The vouch in domain terms, bound to the key its signature verified against (T3).
    pub fn into_member_vouch(self, received_at_ms: u64) -> Result<MemberVouch, RecordError> {
        let member_key = *self.body.member_key()?.as_bytes();
        Ok(MemberVouch {
            voucher: self.body.voucher,
            voucher_key: *self.signer_key.as_bytes(),
            member: self.body.member,
            member_key,
            sequence: self.body.sequence,
            expires_at_ms: expiry(received_at_ms, self.body.expires_in_seconds),
            router: self.body.router,
            withdrawn: self.body.withdrawn,
        })
    }
}

const HEX: &[u8; 16] = b"0123456789abcdef";

fn to_hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(HEX[usize::from(byte >> 4)] as char);
        text.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    text
}

fn from_hex(text: &str, max: usize) -> Result<Vec<u8>, RecordError> {
    if text.is_empty() || !text.len().is_multiple_of(2) || text.len() > max * 2 {
        return Err(RecordError::Invalid("hex field length"));
    }
    let nibble = |byte: u8| match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        _ => Err(RecordError::Invalid("hex field is not lowercase hex")),
    };
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| Ok((nibble(pair[0])? << 4) | nibble(pair[1])?))
        .collect()
}

/// The exact bytes a signer signs: the domain tag, then the JSON encoding of the body.
pub fn signing_message<B: RecordBody>(body: &B) -> Result<Vec<u8>, RecordError> {
    let mut message = B::DOMAIN.to_vec();
    serde_json::to_writer(&mut message, body).map_err(|_| RecordError::Malformed)?;
    Ok(message)
}

pub fn sign_record<B: RecordBody>(
    body: B,
    signer: &impl RecordSigner,
) -> Result<SignedRecord<B>, RecordError> {
    body.validate()?;
    let key = signer.signer_key();
    let signature = signer.sign(&signing_message(&body)?)?;
    if key.is_empty()
        || key.len() > MAX_SIGNER_KEY_BYTES
        || signature.is_empty()
        || signature.len() > MAX_SIGNATURE_BYTES
    {
        return Err(RecordError::Signing);
    }
    Ok(SignedRecord {
        body,
        signer_key: to_hex(&key),
        signature: to_hex(&signature),
    })
}

/// Check a record's form (body rules, key and signature encoding) without verifying it.
pub fn check_record_form<B: RecordBody>(record: &SignedRecord<B>) -> Result<(), RecordError> {
    record.body.validate()?;
    from_hex(&record.signer_key, MAX_SIGNER_KEY_BYTES)?;
    from_hex(&record.signature, MAX_SIGNATURE_BYTES)?;
    Ok(())
}

pub fn encode_record<B: RecordBody>(record: &SignedRecord<B>) -> Result<Vec<u8>, RecordError> {
    check_record_form(record)?;
    let bytes = serde_json::to_vec(record).map_err(|_| RecordError::Malformed)?;
    if bytes.len() > MAX_RECORD_BYTES {
        return Err(RecordError::Oversize);
    }
    Ok(bytes)
}

/// Decode and check form only. The result is **not** trusted until [`verify_record`] succeeds.
pub fn decode_record<B: RecordBody>(bytes: &[u8]) -> Result<SignedRecord<B>, RecordError> {
    if bytes.len() > MAX_RECORD_BYTES {
        return Err(RecordError::Oversize);
    }
    let record: SignedRecord<B> =
        serde_json::from_slice(bytes).map_err(|_| RecordError::Malformed)?;
    check_record_form(&record)?;
    Ok(record)
}

/// Accept a record only for `network`, signed by the key whose digest is `signer_pin`: the key
/// pinned for the record's signer directly or through a vouch. The caller looks the pin up by
/// [`RecordBody::signer`]; sequence, expiry and replay are checked by the record store.
pub fn verify_record<B: RecordBody>(
    record: &SignedRecord<B>,
    network: NetworkId,
    signer_pin: SpkiSha256,
    verifier: &impl RecordVerifier,
) -> Result<Verified<B>, RecordError> {
    check_record_form(record)?;
    if record.body.network() != network {
        return Err(RecordError::WrongNetwork);
    }
    let key = from_hex(&record.signer_key, MAX_SIGNER_KEY_BYTES)?;
    if verifier.key_digest(&key) != Some(signer_pin) {
        return Err(RecordError::UnknownSigner);
    }
    let signature = from_hex(&record.signature, MAX_SIGNATURE_BYTES)?;
    if !verifier.verify(&key, &signing_message(&record.body)?, &signature) {
        return Err(RecordError::BadSignature);
    }
    Ok(Verified {
        body: record.body.clone(),
        signer_key: signer_pin,
    })
}
