//! P14-004: structure-aware generated control messages. Byte-level mutation (`control.rs`,
//! `control_session_fuzz.rs`) almost always breaks the JSON syntax, so it rarely reaches the
//! conversion of Hello facts into domain types. These cases start from fully populated valid
//! envelopes of every message type and change the JSON tree itself: a value replaced by another
//! of any type, a number pushed to an edge, a string swapped for a hostile one, a key removed or
//! added, a list grown, shrunk or duplicated. Everything is seeded, so a failure reproduces.
//!
//! Properties, for every generated frame:
//! - decoding never panics;
//! - whatever decodes is a valid domain value: it encodes again (encoding validates) and decodes
//!   back to the same message.

use blueroute_core::{
    CapabilitySource, IpPrefix, LinkQuality, NetworkBackend, NetworkId, NodeCapabilities, NodeId,
    PowerState, Sourced,
};
use blueroute_protocol::control::{
    CONTROL_VERSION, ControlEnvelope, ControlMessage, HelloFacts, decode_control_frame,
    encode_control_frame,
};
use serde_json::{Map, Value, json};

const CASES: usize = 16_384;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

fn sourced<T>(value: T, source: CapabilitySource) -> Option<Sourced<T>> {
    Some(Sourced::new(value, source))
}

fn full_facts() -> HelloFacts {
    HelloFacts {
        software_version: "0.1.0+git.abc_1".into(),
        capabilities: NodeCapabilities {
            adapter_usable: sourced(true, CapabilitySource::Discovered),
            panu: sourced(true, CapabilitySource::Measured),
            nap: sourced(false, CapabilitySource::Configured),
            routing: sourced(true, CapabilitySource::ConservativeDefault),
            network_backend: sourced(NetworkBackend::NetworkManager, CapabilitySource::Discovered),
            connection_policy_ceiling: sourced(4, CapabilitySource::Configured),
            link_quality: sourced(LinkQuality::new(80), CapabilitySource::Measured),
            power_state: sourced(
                PowerState::Battery { percent: 55 },
                CapabilitySource::Measured,
            ),
            has_internet: sourced(false, CapabilitySource::Discovered),
            willing_to_share_internet: sourced(false, CapabilitySource::Configured),
        },
        segment: Some(IpPrefix::new("10.201.44.0".parse().unwrap(), 24).unwrap()),
        direct_neighbors: vec![NodeId::from_bytes([7; 16]), NodeId::from_bytes([8; 16])],
    }
}

/// One valid envelope of every message type, as JSON trees to mutate.
fn baselines() -> Vec<Value> {
    let messages = [
        ControlMessage::Hello {
            challenge: [5; 16],
            facts: full_facts(),
        },
        ControlMessage::HelloAck {
            challenge: [6; 16],
            facts: HelloFacts {
                capabilities: NodeCapabilities {
                    power_state: sourced(PowerState::AcPowered, CapabilitySource::Measured),
                    ..full_facts().capabilities
                },
                ..full_facts()
            },
        },
        ControlMessage::Heartbeat,
        ControlMessage::Goodbye,
        ControlMessage::NetworkClosed,
    ];
    messages
        .into_iter()
        .map(|message| {
            let envelope = ControlEnvelope {
                version: CONTROL_VERSION,
                network: NetworkId::from_bytes([2; 16]),
                sender: NodeId::from_bytes([3; 16]),
                session_id: [4; 16],
                sequence: 9,
                message,
            };
            // Every baseline is itself valid, so the mutations start from the success path.
            let framed = encode_control_frame(&envelope).unwrap();
            assert_eq!(decode_control_frame(&framed).unwrap(), envelope);
            serde_json::to_value(&envelope).unwrap()
        })
        .collect()
}

fn numbers() -> Vec<Value> {
    vec![
        json!(0),
        json!(1),
        json!(-1),
        json!(2),
        json!(24),
        json!(32),
        json!(33),
        json!(100),
        json!(101),
        json!(255),
        json!(256),
        json!(65_535),
        json!(65_536),
        json!(u32::MAX),
        json!(u64::MAX),
        json!(i64::MIN),
        json!(1.5),
        json!(1e300),
    ]
}

fn strings() -> Vec<Value> {
    vec![
        json!(""),
        json!(" "),
        json!("0.1.0"),
        json!("x".repeat(64)),
        json!("x".repeat(65)),
        json!("bad\nversion"),
        json!("v1\u{202e}"),
        json!("\u{0}"),
        json!("\u{1b}[31m"),
        json!("09090909090909090909090909090909"),
        json!("00000000000000000000000000000000"),
        json!("03030303030303030303030303030303"),
        // The baseline's first neighbour: replacing the second one with it makes a duplicate.
        json!("07070707070707070707070707070707"),
        json!("0909090909090909090909090909090"),
        json!("090909090909090909090909090909090"),
        json!("GGGGGGGGGGGGGGGGGGGGGGGGGGGGGGGG"),
        json!("10.201.44.0"),
        json!("10.201.44.9"),
        json!("2001:db8::"),
        json!("discovered"),
        json!("measured"),
        json!("configured"),
        json!("conservative_default"),
        json!("network_manager"),
        json!("ac_powered"),
        json!("battery"),
        json!("hello"),
        json!("hello_ack"),
        json!("heartbeat"),
        json!("goodbye"),
        json!("network_closed"),
        json!("route_update"),
    ]
}

fn any_value(rng: &mut Rng) -> Value {
    match rng.below(7) {
        0 => Value::Null,
        1 => Value::Bool(rng.below(2) == 0),
        2 => rng.pick(&numbers()).clone(),
        3 => rng.pick(&strings()).clone(),
        4 => json!([]),
        5 => json!([1, 2, 3]),
        _ => json!({"x": 1}),
    }
}

/// Every node below the root, as a JSON pointer.
fn paths(value: &Value, prefix: String, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let path = format!("{prefix}/{}", key.replace('~', "~0").replace('/', "~1"));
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

fn mutate(tree: &mut Value, rng: &mut Rng) {
    let mut all = Vec::new();
    paths(tree, String::new(), &mut all);
    let path = rng.pick(&all).clone();
    let (parent_path, key) = path.rsplit_once('/').unwrap();
    let parent = tree.pointer_mut(parent_path).unwrap();
    let operation = rng.below(6);
    match parent {
        Value::Object(map) => {
            let key = key.replace("~1", "/").replace("~0", "~");
            match operation {
                0 => {
                    map.remove(&key);
                }
                1 => {
                    map.insert("unexpected".to_owned(), any_value(rng));
                }
                _ => {
                    let replacement = similar_or_any(&map[&key], rng);
                    map.insert(key, replacement);
                }
            }
        }
        Value::Array(items) => {
            let index: usize = key.parse().unwrap();
            match operation {
                0 => {
                    items.remove(index);
                }
                1 => {
                    let copy = items[index].clone();
                    items.push(copy);
                }
                2 => {
                    let copy = items[index].clone();
                    items.extend(std::iter::repeat_n(copy, 40));
                }
                3 if items[index].as_str().is_some_and(|id| id.len() == 32) => {
                    // Distinct IDs, so a list can pass every per-item rule and only its length
                    // can reject it.
                    let extra = 24 + rng.below(16);
                    items.extend((0..extra).map(|n| json!(format!("{:032x}", 0x1000 + n))));
                }
                _ => items[index] = similar_or_any(&items[index], rng),
            }
        }
        _ => unreachable!("a path's parent is a container"),
    }
}

/// Mostly a value of the same kind (so conversion, not only type checking, is reached), and
/// sometimes anything at all.
fn similar_or_any(current: &Value, rng: &mut Rng) -> Value {
    if rng.below(4) == 0 {
        return any_value(rng);
    }
    match current {
        Value::Bool(value) => Value::Bool(!value),
        // Zero is the commonest boundary (identities, sequence, ceiling), so it gets its own share.
        Value::Number(_) => match rng.below(4) {
            0 => json!(0),
            1 => json!(rng.below(256)),
            _ => rng.pick(&numbers()).clone(),
        },
        Value::String(_) => rng.pick(&strings()).clone(),
        Value::Array(items) => {
            let mut items = items.clone();
            items.truncate(rng.below(items.len() + 1));
            Value::Array(items)
        }
        Value::Object(map) => {
            let mut map: Map<String, Value> = map.clone();
            if let Some(key) = map.keys().next().cloned() {
                map.remove(&key);
            }
            Value::Object(map)
        }
        Value::Null => any_value(rng),
    }
}

/// The domain rules, written out again independently of the decoder, so a rule deleted from the
/// decoder is caught here rather than passed by a round trip through the same check.
fn assert_domain_invariants(envelope: &ControlEnvelope, case: usize, tree: &Value) {
    let zero_node = NodeId::from_bytes([0; 16]);
    let context = format!("case {case}: {tree}");
    assert_eq!(envelope.version, CONTROL_VERSION, "{context}");
    assert_ne!(
        envelope.network,
        NetworkId::from_bytes([0; 16]),
        "{context}"
    );
    assert_ne!(envelope.sender, zero_node, "{context}");
    assert!(
        envelope.session_id.iter().any(|byte| *byte != 0),
        "{context}"
    );
    assert_ne!(envelope.sequence, 0, "{context}");
    let (ControlMessage::Hello { challenge, facts }
    | ControlMessage::HelloAck { challenge, facts }) = &envelope.message
    else {
        return;
    };
    assert!(challenge.iter().any(|byte| *byte != 0), "{context}");
    let version = &facts.software_version;
    assert!(!version.is_empty() && version.len() <= 64, "{context}");
    assert!(
        version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-+_".contains(&byte)),
        "{context}"
    );
    assert!(facts.direct_neighbors.len() <= 32, "{context}");
    let mut seen = std::collections::BTreeSet::new();
    for neighbor in &facts.direct_neighbors {
        assert!(
            *neighbor != zero_node && *neighbor != envelope.sender && seen.insert(*neighbor),
            "{context}"
        );
    }
    if let Some(segment) = facts.segment {
        assert_eq!(
            blueroute_core::normalized_ipv4_prefix(segment).ok(),
            Some(segment),
            "{context}"
        );
    }
    let capabilities = &facts.capabilities;
    if let Some(quality) = &capabilities.link_quality {
        assert!(quality.value.score <= 100, "{context}");
    }
    if let Some(ceiling) = &capabilities.connection_policy_ceiling {
        assert_ne!(ceiling.value, 0, "{context}");
    }
    if let Some(Sourced {
        value: PowerState::Battery { percent },
        ..
    }) = &capabilities.power_state
    {
        assert!(*percent <= 100, "{context}");
    }
}

fn frame(tree: &Value) -> Vec<u8> {
    let payload = serde_json::to_vec(tree).unwrap();
    let mut framed = (payload.len() as u32).to_be_bytes().to_vec();
    framed.extend(payload);
    framed
}

#[test]
fn generated_messages_decode_only_to_valid_values_that_round_trip() {
    let baselines = baselines();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut accepted, mut rejected) = (0_usize, 0_usize);
    let mut accepted_hello_like = 0_usize;
    for case in 0..CASES {
        let mut tree = rng.pick(&baselines).clone();
        // Half the cases change one thing, so a single out-of-range value is not hidden behind a
        // second change that the decoder rejects first.
        let changes = if rng.below(2) == 0 {
            1
        } else {
            2 + rng.below(2)
        };
        for _ in 0..changes {
            mutate(&mut tree, &mut rng);
        }
        let framed = frame(&tree);
        match decode_control_frame(&framed) {
            Ok(envelope) => {
                accepted += 1;
                assert_domain_invariants(&envelope, case, &tree);
                if matches!(
                    envelope.message,
                    ControlMessage::Hello { .. } | ControlMessage::HelloAck { .. }
                ) {
                    accepted_hello_like += 1;
                }
                let again = encode_control_frame(&envelope).unwrap_or_else(|error| {
                    panic!("case {case}: decoded value does not encode again: {error}: {tree}")
                });
                assert_eq!(
                    decode_control_frame(&again).unwrap(),
                    envelope,
                    "case {case}: round trip changed the message: {tree}"
                );
            }
            Err(_) => rejected += 1,
        }
    }
    eprintln!("accepted {accepted} (Hello or HelloAck {accepted_hello_like}), rejected {rejected}");
    // Both paths are really exercised, including Hello facts that convert successfully.
    assert!(rejected > CASES / 4, "rejected {rejected} of {CASES}");
    assert!(accepted > CASES / 20, "accepted {accepted} of {CASES}");
    assert!(
        accepted_hello_like > CASES / 50,
        "accepted Hello or HelloAck {accepted_hello_like} of {CASES}"
    );
}

/// The edges the generator relies on are rejected on their own, so a property pass is not a
/// generator that never reaches them.
#[test]
fn single_edge_values_in_hello_facts_are_rejected() {
    let hello = baselines().remove(0);
    for (pointer, value) in [
        (
            "/message/data/facts/capabilities/link_quality/value/score",
            json!(101),
        ),
        (
            "/message/data/facts/capabilities/connection_policy_ceiling/value",
            json!(0),
        ),
        (
            "/message/data/facts/capabilities/power_state/value/battery/percent",
            json!(101),
        ),
        (
            "/message/data/facts/software_version",
            json!("x".repeat(65)),
        ),
        ("/message/data/facts/software_version", json!("v1\u{202e}")),
        (
            "/message/data/facts/direct_neighbors/0",
            json!("03030303030303030303030303030303"),
        ),
        (
            "/message/data/facts/direct_neighbors/1",
            json!("07070707070707070707070707070707"),
        ),
        (
            "/message/data/facts/direct_neighbors/0",
            json!("00000000000000000000000000000000"),
        ),
        ("/message/data/challenge", json!(vec![0; 16])),
        ("/sequence", json!(0)),
        ("/version", json!(2)),
    ] {
        let mut tree = hello.clone();
        *tree
            .pointer_mut(pointer)
            .unwrap_or_else(|| panic!("baseline has no {pointer}")) = value;
        assert!(
            decode_control_frame(&frame(&tree)).is_err(),
            "{pointer} edge was accepted: {tree}"
        );
    }
}

/// Every field of every baseline, replaced in turn by every edge value (and, for lists, by an
/// all-zero list of the same length and by a list grown with distinct IDs). The same properties
/// hold for each. Unlike the random cases this does not depend on the seed: a decoder that
/// drops any single-field rule is caught here.
#[test]
fn every_single_field_edge_replacement_keeps_the_properties() {
    let mut replacements: Vec<Value> = numbers();
    replacements.extend(strings());
    replacements.extend([
        Value::Null,
        Value::Bool(true),
        Value::Bool(false),
        json!([]),
        json!({}),
    ]);
    let (mut accepted, mut rejected) = (0_usize, 0_usize);
    let mut case = 0_usize;
    for baseline in baselines() {
        let mut all = Vec::new();
        paths(&baseline, String::new(), &mut all);
        for path in &all {
            let mut candidates = replacements.clone();
            if let Some(items) = baseline.pointer(path).and_then(Value::as_array) {
                candidates.push(Value::Array(vec![json!(0); items.len()]));
                let mut grown = items.clone();
                grown.extend((0..40).map(|n| json!(format!("{:032x}", 0x1000 + n))));
                candidates.push(Value::Array(grown));
            }
            for candidate in candidates {
                case += 1;
                let mut tree = baseline.clone();
                *tree.pointer_mut(path).unwrap() = candidate;
                match decode_control_frame(&frame(&tree)) {
                    Ok(envelope) => {
                        accepted += 1;
                        assert_domain_invariants(&envelope, case, &tree);
                        let again = encode_control_frame(&envelope).unwrap();
                        assert_eq!(decode_control_frame(&again).unwrap(), envelope);
                    }
                    Err(_) => rejected += 1,
                }
            }
        }
    }
    eprintln!("single-field sweep: accepted {accepted}, rejected {rejected}");
    assert!(accepted > 0 && rejected > 0);
}
