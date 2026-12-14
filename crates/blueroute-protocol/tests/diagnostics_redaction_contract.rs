//! Diagnostic API privacy and forward-compatibility regressions.
//!
//! The typed diagnostics contract intentionally has no field for raw API
//! error details, credentials or private-key material. Unknown fields supplied
//! by a newer or malicious producer must not be carried into re-serialized
//! snapshots by an older consumer.

use blueroute_core::{HealthLevel, NodeCapabilities};
use blueroute_protocol::{ApiVersion, DiagnosticSnapshot};
use serde_json::{Value, json};

fn snapshot() -> DiagnosticSnapshot {
    DiagnosticSnapshot {
        api_version: ApiVersion::CURRENT,
        health: HealthLevel::Degraded,
        current_network: None,
        visible_nodes: 0,
        capabilities: NodeCapabilities::default(),
        local_control_tls_spki_sha256: None,
        system: None,
        observed_peers: None,
        interfaces: None,
        routes: None,
        topology: None,
        recent_link_transitions: None,
        proposed_topology: None,
        authenticated_control_peers: None,
        recent_errors: Vec::new(),
        closing_network: None,
        unresolved_leave: None,
    }
}

#[test]
fn diagnostics_drop_unrecognized_sensitive_fields_on_typed_round_trip() {
    const SENTINEL: &str = "PRIVATE_MATERIAL_MUST_NOT_APPEAR";
    let mut wire = serde_json::to_value(snapshot()).unwrap();
    wire["private_key"] = json!(SENTINEL);
    wire["credentials"] = json!({"password": SENTINEL});
    wire["recent_errors"] = json!([{
        "timestamp_unix_ms": 1234,
        "operation": "JoinNetwork",
        "failure_class": "denied",
        "raw_error_message": SENTINEL,
        "authorization_token": SENTINEL
    }]);

    let typed: DiagnosticSnapshot = serde_json::from_value(wire).unwrap();
    assert_eq!(typed.recent_errors.len(), 1);
    assert_eq!(typed.recent_errors[0].operation, "JoinNetwork");
    assert_eq!(typed.recent_errors[0].failure_class, "denied");

    let normalized = serde_json::to_string(&typed).unwrap();
    assert!(!normalized.contains(SENTINEL));
    assert!(!normalized.contains("private_key"));
    assert!(!normalized.contains("credentials"));
    assert!(!normalized.contains("raw_error_message"));
    assert!(!normalized.contains("authorization_token"));
}

#[test]
fn diagnostics_do_not_invent_observations_when_fields_are_absent() {
    let mut wire = serde_json::to_value(snapshot()).unwrap();
    for field in [
        "system",
        "observed_peers",
        "interfaces",
        "routes",
        "topology",
    ] {
        wire.as_object_mut().unwrap().remove(field);
    }
    let typed: DiagnosticSnapshot = serde_json::from_value(wire).unwrap();
    assert!(typed.system.is_none());
    assert!(typed.observed_peers.is_none());
    assert!(typed.interfaces.is_none());
    assert!(typed.routes.is_none());
    assert!(typed.topology.is_none());

    let encoded: Value = serde_json::to_value(typed).unwrap();
    assert!(encoded["interfaces"].is_null());
    assert!(encoded["routes"].is_null());
}

/// CCF-INTEGRATION-03: the closure fields added by C-02 and CCR-R1 (`closing_network`,
/// `unresolved_leave`) carry a network identity, in its own field and in their text. A support
/// bundle holding them shows neither, and the two references to one network share a placeholder.
#[test]
fn closure_fields_in_a_support_bundle_are_redacted() {
    use blueroute_core::NetworkId;
    use blueroute_protocol::{ClosingNetwork, UnresolvedLeave, support_bundle};
    let closing = NetworkId::from_bytes([0xa7; 16]);
    let unresolved = NetworkId::from_bytes([0x5c; 16]);
    let mut diagnostics = snapshot();
    diagnostics.closing_network = Some(ClosingNetwork {
        network: closing,
        last_error: Some(format!("could not stop the host of {closing}")),
    });
    diagnostics.unresolved_leave = Some(UnresolvedLeave {
        network: Some(unresolved),
        reason: format!("the leave of {unresolved} was not resolved"),
    });
    let mut bundle = json!({ "diagnostics": diagnostics });
    support_bundle::redact(&mut bundle);
    let text = bundle.to_string();
    for id in [closing.to_string(), unresolved.to_string()] {
        assert!(!text.contains(&id), "{text}");
        assert!(!text.contains(&id[..8]), "{text}");
    }
    let closing_field = bundle["diagnostics"]["closing_network"]["network"]
        .as_str()
        .unwrap();
    let error = bundle["diagnostics"]["closing_network"]["last_error"]
        .as_str()
        .unwrap();
    assert!(error.ends_with(closing_field), "{error} / {closing_field}");
    let leave_field = bundle["diagnostics"]["unresolved_leave"]["network"]
        .as_str()
        .unwrap();
    assert_ne!(closing_field, leave_field);
    let reason = bundle["diagnostics"]["unresolved_leave"]["reason"]
        .as_str()
        .unwrap();
    assert!(reason.contains(leave_field), "{reason}");
}
