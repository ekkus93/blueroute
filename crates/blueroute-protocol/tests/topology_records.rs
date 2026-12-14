//! P8-005 S1 / P9-004 T2: hostile and generated tests for origin-signed topology records.
//!
//! The crypto here is a deterministic stand-in so the protocol rules can be tested alone; the
//! daemon's ECDSA P-256 implementation has its own tests. The stand-in still binds the signature
//! to the exact key and message, which is all these rules rely on.
use std::net::{IpAddr, Ipv4Addr};

use blueroute_core::{IpPrefix, LinkHealth, NetworkId, NodeId, PowerState, SegmentId};
use blueroute_protocol::control::decode_control_frame;
use blueroute_protocol::peer_pin::SpkiSha256;
use blueroute_protocol::topology_record::{
    HostedSegment, LinkStateBody, MAX_RECORD_BYTES, MAX_RECORD_ENTRIES, MemberVouchBody,
    RecordCandidate, RecordCapabilities, RecordError, RecordLink, RecordSigner, RecordVerifier,
    SignedLinkState, SignedMemberVouch, decode_record, encode_radio_address, encode_record,
    sign_record, verify_record,
};
use serde_json::{Value, json};

/// A 32-byte keyed mix: not cryptography, only a deterministic stand-in bound to key and message.
fn mix(parts: &[&[u8]]) -> [u8; 32] {
    let mut state = [
        0x6a09_e667_f3bc_c908_u64,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
    ];
    for part in parts {
        for byte in part.iter().chain(&[0xff]) {
            for (index, lane) in state.iter_mut().enumerate() {
                *lane = (*lane ^ u64::from(*byte))
                    .wrapping_mul(0x0100_0000_01b3)
                    .rotate_left(5 + index as u32);
            }
        }
    }
    let mut out = [0; 32];
    for (index, lane) in state.iter().enumerate() {
        out[index * 8..index * 8 + 8].copy_from_slice(&lane.to_be_bytes());
    }
    out
}

struct Key(Vec<u8>);

impl RecordSigner for Key {
    fn signer_key(&self) -> Vec<u8> {
        self.0.clone()
    }

    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, RecordError> {
        Ok(mix(&[b"sig", &self.0, message]).to_vec())
    }
}

struct Crypto;

impl RecordVerifier for Crypto {
    fn key_digest(&self, signer_key: &[u8]) -> Option<SpkiSha256> {
        SpkiSha256::from_verified_certificate_digest(mix(&[b"key", signer_key])).ok()
    }

    fn verify(&self, signer_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
        signature == mix(&[b"sig", signer_key, message])
    }
}

fn node(value: u8) -> NodeId {
    NodeId::from_bytes([value; 16])
}

fn network() -> NetworkId {
    NetworkId::from_bytes([0x42; 16])
}

fn segment(value: u8) -> SegmentId {
    SegmentId::from_bytes([value; 16])
}

fn key(value: u8) -> Key {
    Key(vec![value; 91])
}

fn pin(value: u8) -> SpkiSha256 {
    Crypto.key_digest(&key(value).0).unwrap()
}

fn link_state() -> LinkStateBody {
    LinkStateBody {
        network: network(),
        origin: node(1),
        sequence: 7,
        expires_in_seconds: 60,
        capabilities: RecordCapabilities {
            adapter_usable: Some(true),
            nap: Some(true),
            panu: Some(true),
            routing: Some(true),
            ceiling: Some(4),
            power: Some(PowerState::Battery { percent: 55 }),
        },
        hosted_segment: Some(HostedSegment {
            segment: segment(9),
            prefix: IpPrefix {
                address: IpAddr::V4(Ipv4Addr::new(10, 1, 2, 0)),
                prefix_len: 24,
            },
        }),
        uplink: Some(node(2)),
        links: vec![
            RecordLink {
                peer: node(2),
                segment: segment(8),
                health: LinkHealth::Healthy,
            },
            RecordLink {
                peer: node(3),
                segment: segment(9),
                health: LinkHealth::Degraded,
            },
        ],
        candidates: vec![
            RecordCandidate {
                peer: node(2),
                path_cost: 20,
                quality: Some(70),
                stable: true,
            },
            RecordCandidate {
                peer: node(4),
                path_cost: 35,
                quality: None,
                stable: false,
            },
        ],
        radio_address: None,
    }
}

fn vouch() -> MemberVouchBody {
    MemberVouchBody {
        network: network(),
        voucher: node(1),
        member: node(3),
        member_key: pin(3).to_canonical_hex(),
        sequence: 2,
        expires_in_seconds: 90,
        router: true,
        withdrawn: false,
    }
}

fn signed_state() -> SignedLinkState {
    sign_record(link_state(), &key(1)).unwrap()
}

#[test]
fn signed_records_round_trip_and_verify() {
    let record = signed_state();
    let bytes = encode_record(&record).unwrap();
    let decoded: SignedLinkState = decode_record(&bytes).unwrap();
    assert_eq!(decoded, record);
    let verified = verify_record(&decoded, network(), pin(1), &Crypto).unwrap();
    assert_eq!(verified.body(), &link_state());

    let vouch_record = sign_record(vouch(), &key(1)).unwrap();
    let decoded: SignedMemberVouch = decode_record(&encode_record(&vouch_record).unwrap()).unwrap();
    let verified = verify_record(&decoded, network(), pin(1), &Crypto).unwrap();
    assert_eq!(verified.body().member_key().unwrap(), pin(3));
}

#[test]
fn wrong_signer_network_or_signature_is_refused() {
    let record = signed_state();
    // Signed by a key other than the one pinned for the origin (a relay re-signing, say).
    assert_eq!(
        verify_record(&record, network(), pin(2), &Crypto),
        Err(RecordError::UnknownSigner)
    );
    let forged = sign_record(link_state(), &key(2)).unwrap();
    assert_eq!(
        verify_record(&forged, network(), pin(1), &Crypto),
        Err(RecordError::UnknownSigner)
    );
    assert_eq!(
        verify_record(&record, NetworkId::from_bytes([0x43; 16]), pin(1), &Crypto),
        Err(RecordError::WrongNetwork)
    );
    // Any change to the body after signing breaks the signature.
    let mut altered = record.clone();
    altered.body.candidates[0].path_cost = 1;
    assert_eq!(
        verify_record(&altered, network(), pin(1), &Crypto),
        Err(RecordError::BadSignature)
    );
    let mut altered = record.clone();
    altered.body.sequence += 1;
    assert_eq!(
        verify_record(&altered, network(), pin(1), &Crypto),
        Err(RecordError::BadSignature)
    );
    // A signature for the other record type never verifies (domain separation).
    let vouch_record = sign_record(vouch(), &key(1)).unwrap();
    let mut swapped = record;
    swapped.signature = vouch_record.signature;
    assert_eq!(
        verify_record(&swapped, network(), pin(1), &Crypto),
        Err(RecordError::BadSignature)
    );
}

/// P9-004 T6d2: the radio address hint is signed with the record, absent from the encoding when
/// unknown, and accepted only as a canonical unicast address.
#[test]
fn a_radio_address_hint_is_signed_canonical_and_unicast() {
    let address = [0x02, 0x11, 0x22, 0x33, 0x44, 0x55];
    let body = LinkStateBody {
        radio_address: Some(encode_radio_address(address)),
        ..link_state()
    };
    let record = sign_record(body.clone(), &key(1)).unwrap();
    let decoded: SignedLinkState = decode_record(&encode_record(&record).unwrap()).unwrap();
    let verified = verify_record(&decoded, network(), pin(1), &Crypto).unwrap();
    assert_eq!(verified.body().radio_address().unwrap(), Some(address));
    // A record without the hint encodes exactly as before: no such key at all.
    let plain = serde_json::to_value(signed_state()).unwrap();
    assert!(plain["body"].get("radio_address").is_none());
    // Altering the hint breaks the signature.
    let mut altered = serde_json::to_value(&record).unwrap();
    altered["body"]["radio_address"] = json!("021122334456");
    let altered: SignedLinkState = decode_tree(&altered).unwrap();
    assert!(verify_record(&altered, network(), pin(1), &Crypto).is_err());
    for bad in [
        "02112233445",
        "0211223344556",
        "02:11:22:33:44:55",
        "0211223344AA",
        "000000000000",
        "ffffffffffff",
        "011122334455",
        "",
    ] {
        let invalid = LinkStateBody {
            radio_address: Some(bad.to_owned()),
            ..link_state()
        };
        assert!(
            sign_record(invalid, &key(1)).is_err(),
            "{bad} must be refused"
        );
        let mut tree = tree();
        tree["body"]["radio_address"] = json!(bad);
        assert!(decode_tree(&tree).is_err(), "{bad} must not decode");
    }
}

fn tree() -> Value {
    serde_json::to_value(signed_state()).unwrap()
}

fn decode_tree(value: &Value) -> Result<SignedLinkState, RecordError> {
    decode_record(&serde_json::to_vec(value).unwrap())
}

#[test]
fn malformed_and_non_canonical_records_are_refused() {
    type Edit = Box<dyn Fn(&mut Value)>;
    let edits: Vec<(&str, Edit)> = vec![
        ("unknown top field", Box::new(|t| t["extra"] = json!(1))),
        (
            "unknown body field",
            Box::new(|t| t["body"]["route"] = json!("10.0.0.0/8")),
        ),
        (
            "unknown capability",
            Box::new(|t| t["body"]["capabilities"]["gateway"] = json!(true)),
        ),
        (
            "unknown candidate field",
            Box::new(|t| t["body"]["candidates"][0]["rssi"] = json!(-40)),
        ),
        (
            "missing body field",
            Box::new(|t| {
                t["body"].as_object_mut().unwrap().remove("links");
            }),
        ),
        (
            "zero sequence",
            Box::new(|t| t["body"]["sequence"] = json!(0)),
        ),
        (
            "zero lifetime",
            Box::new(|t| t["body"]["expires_in_seconds"] = json!(0)),
        ),
        (
            "long lifetime",
            Box::new(|t| t["body"]["expires_in_seconds"] = json!(121)),
        ),
        (
            "zero ceiling",
            Box::new(|t| t["body"]["capabilities"]["ceiling"] = json!(0)),
        ),
        (
            "battery over 100",
            Box::new(|t| t["body"]["capabilities"]["power"] = json!({"battery": {"percent": 101}})),
        ),
        (
            "self uplink",
            Box::new(|t| t["body"]["uplink"] = json!(node(1).to_string())),
        ),
        (
            "zero origin",
            Box::new(|t| t["body"]["origin"] = json!("0".repeat(32))),
        ),
        (
            "non-canonical prefix",
            Box::new(|t| t["body"]["hosted_segment"]["prefix"]["address"] = json!("10.1.2.7")),
        ),
        (
            "IPv6 prefix",
            Box::new(|t| t["body"]["hosted_segment"]["prefix"]["address"] = json!("fd00::")),
        ),
        (
            "unsorted links",
            Box::new(|t| {
                t["body"]["links"].as_array_mut().unwrap().reverse();
            }),
        ),
        (
            "duplicate candidate",
            Box::new(|t| {
                let first = t["body"]["candidates"][0].clone();
                t["body"]["candidates"][1] = first;
            }),
        ),
        (
            "self candidate",
            Box::new(|t| t["body"]["candidates"][0]["peer"] = json!(node(1).to_string())),
        ),
        (
            "zero cost",
            Box::new(|t| t["body"]["candidates"][0]["path_cost"] = json!(0)),
        ),
        (
            "quality over 100",
            Box::new(|t| t["body"]["candidates"][0]["quality"] = json!(101)),
        ),
        (
            "uppercase signature",
            Box::new(|t| {
                let upper = t["signature"].as_str().unwrap().to_uppercase();
                t["signature"] = json!(upper);
            }),
        ),
        (
            "odd-length key",
            Box::new(|t| t["signer_key"] = json!("abc")),
        ),
        ("empty signature", Box::new(|t| t["signature"] = json!(""))),
        (
            "long signature",
            Box::new(|t| t["signature"] = json!("ab".repeat(161))),
        ),
        (
            "long key",
            Box::new(|t| t["signer_key"] = json!("ab".repeat(513))),
        ),
        ("number as id", Box::new(|t| t["body"]["origin"] = json!(1))),
    ];
    for (label, edit) in edits {
        let mut value = tree();
        edit(&mut value);
        assert!(decode_tree(&value).is_err(), "{label} decoded");
    }
    // Too many entries: 33 distinct candidates.
    let mut body = link_state();
    body.candidates = (10..10 + MAX_RECORD_ENTRIES as u8 + 1)
        .map(|peer| RecordCandidate {
            peer: node(peer),
            path_cost: 1,
            quality: None,
            stable: true,
        })
        .collect();
    assert_eq!(
        sign_record(body, &key(1)),
        Err(RecordError::Invalid("too many entries"))
    );
    // Oversize input is refused before parsing.
    assert_eq!(
        decode_record::<LinkStateBody>(&vec![b' '; MAX_RECORD_BYTES + 1]),
        Err(RecordError::Oversize)
    );
    for bytes in [&b""[..], b"{", b"[]", b"null", &[0xff, 0xfe]] {
        assert_eq!(
            decode_record::<LinkStateBody>(bytes),
            Err(RecordError::Malformed)
        );
    }
}

#[test]
fn invalid_vouches_are_refused() {
    let mut self_vouch = vouch();
    self_vouch.member = self_vouch.voucher;
    let mut zero_key = vouch();
    zero_key.member_key = "0".repeat(64);
    let mut short_key = vouch();
    short_key.member_key = "ab".into();
    let mut zero_sequence = vouch();
    zero_sequence.sequence = 0;
    for body in [self_vouch, zero_key, short_key, zero_sequence] {
        assert!(sign_record(body, &key(1)).is_err());
    }
}

fn record_frame(network_id: NetworkId, message: Value) -> Vec<u8> {
    let envelope = json!({
        "version": 1,
        "network": network_id.to_string(),
        "sender": node(2).to_string(),
        "session_id": vec![7; 16],
        "sequence": 3,
        "message": message,
    });
    let payload = serde_json::to_vec(&envelope).unwrap();
    let mut frame = u32::try_from(payload.len()).unwrap().to_be_bytes().to_vec();
    frame.extend_from_slice(&payload);
    frame
}

/// T5a: the control wire carries both records, relayed by a sender other than their origin, but
/// only in their canonical form and only for the session's own network. The frame is checked for
/// form; trust comes later, from `verify_record`.
#[test]
fn the_control_wire_accepts_only_well_formed_records_for_its_network() {
    use blueroute_protocol::control::ControlMessage;

    let state = serde_json::to_value(signed_state()).unwrap();
    let vouch_record = serde_json::to_value(sign_record(vouch(), &key(1)).unwrap()).unwrap();
    let decoded = decode_control_frame(&record_frame(
        network(),
        json!({"type": "link_state", "data": {"record": state}}),
    ))
    .unwrap();
    let envelope = &decoded;
    assert_eq!(envelope.sender, node(2));
    let ControlMessage::LinkState { record } = &envelope.message else {
        panic!("not a link-state message");
    };
    assert!(verify_record(record, network(), pin(1), &Crypto).is_ok());
    assert!(
        decode_control_frame(&record_frame(
            network(),
            json!({"type": "member_vouch", "data": {"record": vouch_record}})
        ))
        .is_ok()
    );

    let other = NetworkId::from_bytes([0x43; 16]);
    let mut unsorted = state.clone();
    unsorted["body"]["links"].as_array_mut().unwrap().reverse();
    let mut extra = state.clone();
    extra["route"] = json!("10.0.0.0/8");
    let refused = [
        (
            "another network",
            other,
            json!({"type": "link_state", "data": {"record": state}}),
        ),
        (
            "non-canonical record",
            network(),
            json!({"type": "link_state", "data": {"record": unsorted}}),
        ),
        (
            "unknown record field",
            network(),
            json!({"type": "link_state", "data": {"record": extra}}),
        ),
        (
            "unknown data field",
            network(),
            json!({"type": "link_state", "data": {"record": state, "apply": true}}),
        ),
        (
            "missing record",
            network(),
            json!({"type": "link_state", "data": {}}),
        ),
        (
            "vouch body as link state",
            network(),
            json!({"type": "link_state", "data": {"record": vouch_record}}),
        ),
    ];
    for (label, network_id, message) in refused {
        assert!(
            decode_control_frame(&record_frame(network_id, message)).is_err(),
            "{label} accepted"
        );
    }
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }
}

fn paths(value: &Value, prefix: String, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let path = format!("{prefix}/{key}");
                out.push(path.clone());
                paths(child, path, out);
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                let path = format!("{prefix}/{index}");
                out.push(path.clone());
                paths(child, path, out);
            }
        }
        _ => {}
    }
}

fn replacement(rng: &mut Rng, current: &Value) -> Value {
    let pool = [
        json!(null),
        json!(0),
        json!(1),
        json!(100),
        json!(101),
        json!(u64::MAX),
        json!(-1),
        json!(true),
        json!(""),
        json!(node(2).to_string()),
        json!(node(1).to_string()),
        json!("0".repeat(32)),
        json!("10.1.2.0"),
        json!([]),
        json!({}),
    ];
    match current {
        Value::Number(number) => number
            .as_u64()
            .map(|value| json!(value ^ (1 << rng.below(16))))
            .unwrap_or_else(|| pool[rng.below(pool.len())].clone()),
        Value::Bool(value) if rng.below(2) == 0 => json!(!value),
        _ => pool[rng.below(pool.len())].clone(),
    }
}

/// Property: whatever a hostile relay does to the JSON of a signed record, decoding never panics,
/// and a record that still verifies carries exactly the body its origin signed.
#[test]
fn generated_mutations_never_verify_to_a_different_body() {
    let original = tree();
    let mut all_paths = Vec::new();
    paths(&original, String::new(), &mut all_paths);
    let mut rng = Rng(0x7091_0c0f_fee5_1234);
    let (mut decoded, mut verified) = (0, 0);
    for _ in 0..8_192 {
        let mut value = original.clone();
        for _ in 0..1 + rng.below(3) {
            let path = &all_paths[rng.below(all_paths.len())];
            if let Some(slot) = value.pointer_mut(path) {
                *slot = match rng.below(4) {
                    0 => {
                        // Remove an entry or key by replacing the parent's child with null.
                        Value::Null
                    }
                    _ => replacement(&mut rng, slot),
                };
            }
        }
        let Ok(record) = decode_tree(&value) else {
            continue;
        };
        decoded += 1;
        if let Ok(accepted) = verify_record(&record, network(), pin(1), &Crypto) {
            verified += 1;
            assert_eq!(accepted.body(), &link_state());
        }
    }
    // The mutations reach past decoding often enough for the property to mean something.
    assert!(decoded > 200, "only {decoded} decoded");
    println!("decoded {decoded}, verified {verified}");
}

/// End to end (T1 to T3): three members sign their records; each is verified against its pin,
/// stored, and turned into planning inputs and the active graph. Every node computing from the
/// same records gets the same connected plan, and only the links both ends report are active.
#[test]
fn verified_records_become_one_connected_plan_and_graph() {
    use blueroute_core::{
        LinkQuality, MemberReport, ReportOutcome, ReportStore, build_policy_inputs,
        build_reported_topology, connect_nap_stars,
    };
    use std::collections::BTreeSet;

    let candidate = |peer, cost| RecordCandidate {
        peer: node(peer),
        path_cost: cost,
        quality: Some(60),
        stable: true,
    };
    let hub_caps = RecordCapabilities {
        adapter_usable: Some(true),
        nap: Some(true),
        panu: Some(true),
        routing: Some(true),
        ceiling: Some(2),
        power: None,
    };
    let hosted = |seg, third| HostedSegment {
        segment: segment(seg),
        prefix: IpPrefix {
            address: IpAddr::V4(Ipv4Addr::new(10, 9, third, 0)),
            prefix_len: 24,
        },
    };
    // Hub 1 hosts segment 9 with client 3; hub 2 hosts segment 8 with client 4. The hubs hear
    // each other; nobody is attached across them yet.
    let bodies = vec![
        LinkStateBody {
            origin: node(1),
            capabilities: hub_caps,
            hosted_segment: Some(hosted(9, 1)),
            uplink: None,
            links: vec![RecordLink {
                peer: node(3),
                segment: segment(9),
                health: LinkHealth::Healthy,
            }],
            candidates: vec![candidate(2, 20), candidate(3, 10)],
            ..link_state()
        },
        LinkStateBody {
            origin: node(2),
            capabilities: hub_caps,
            hosted_segment: Some(hosted(8, 2)),
            uplink: None,
            links: vec![RecordLink {
                peer: node(4),
                segment: segment(8),
                health: LinkHealth::Healthy,
            }],
            candidates: vec![candidate(1, 20), candidate(4, 10)],
            ..link_state()
        },
        LinkStateBody {
            origin: node(3),
            capabilities: RecordCapabilities {
                nap: Some(false),
                ceiling: None,
                ..hub_caps
            },
            hosted_segment: None,
            uplink: Some(node(1)),
            links: vec![RecordLink {
                peer: node(1),
                segment: segment(9),
                health: LinkHealth::Healthy,
            }],
            // Client 3 also claims to hear hub 2, which does not list it: a one-sided edge.
            candidates: vec![candidate(1, 10), candidate(2, 5)],
            ..link_state()
        },
        LinkStateBody {
            origin: node(4),
            capabilities: RecordCapabilities {
                nap: Some(false),
                ceiling: None,
                ..hub_caps
            },
            hosted_segment: None,
            uplink: Some(node(2)),
            links: vec![RecordLink {
                peer: node(2),
                segment: segment(8),
                health: LinkHealth::Degraded,
            }],
            candidates: vec![candidate(2, 10)],
            ..link_state()
        },
    ];
    let mut store = ReportStore::default();
    for body in bodies {
        let id = body.origin.as_bytes()[0];
        let record = sign_record(body, &key(id)).unwrap();
        let record: SignedLinkState = decode_record(&encode_record(&record).unwrap()).unwrap();
        let report: MemberReport = verify_record(&record, network(), pin(id), &Crypto)
            .unwrap()
            .into_member_report(1_000);
        assert_eq!(report.expires_at_ms, 61_000);
        assert_eq!(store.accept(report, 1_000).unwrap(), ReportOutcome::Stored);
    }
    let inputs = build_policy_inputs(store.current(2_000)).unwrap();
    // Client 3's claim to hear hub 2 is one-sided, so that edge is dropped.
    assert!(
        inputs.candidates[&node(3)]
            .neighbors
            .keys()
            .all(|peer| *peer != node(2))
    );
    assert_eq!(
        inputs.candidates[&node(1)].neighbors[&node(3)].quality,
        Some(LinkQuality::new(60))
    );
    let routers = BTreeSet::from([node(1), node(2)]);
    let plan = connect_nap_stars(&inputs, &routers).unwrap();
    assert_eq!(plan.uplinks.len(), 1);
    assert!(plan.selection.unserved.is_empty());
    assert_eq!(plan.partitions.len(), 1);
    assert_eq!(plan, connect_nap_stars(&inputs, &routers).unwrap());

    let topology = build_reported_topology(store.current(2_000)).unwrap();
    let links: Vec<_> = topology
        .graph
        .links()
        .map(|(_, link)| link.clone())
        .collect();
    assert_eq!(links.len(), 2);
    let degraded = links.iter().find(|link| link.panu == node(4)).unwrap();
    assert_eq!(degraded.health, LinkHealth::Degraded);
    assert_eq!(degraded.cost, 10);
    // After expiry nothing is left.
    assert_eq!(store.current(61_000).count(), 0);
}

#[test]
fn a_verified_vouch_is_bound_to_the_key_it_verified_against() {
    let record = sign_record(vouch(), &key(1)).unwrap();
    let verified = verify_record(&record, network(), pin(1), &Crypto).unwrap();
    assert_eq!(verified.signer_key(), pin(1));
    let vouch = verified.into_member_vouch(5_000).unwrap();
    assert_eq!(vouch.voucher_key, *pin(1).as_bytes());
    assert_eq!(vouch.member_key, *pin(3).as_bytes());
    assert_eq!(vouch.expires_at_ms, 95_000);
    assert!(vouch.router);
}
