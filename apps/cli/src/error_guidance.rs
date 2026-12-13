//! Typed troubleshooting guidance for CLI users and JSON automation.
//! Advice is chosen from the exit category, not untrusted daemon error text.
const GUIDE: &str = "https://github.com/ekkus93/blueroute/blob/master/docs/TROUBLESHOOTING.md";
const ADMIN_GUIDE: &str = "https://github.com/ekkus93/blueroute/blob/master/docs/ADMINISTRATOR.md";

use blueroute_protocol::AuthorizationRefusal;

/// A specific failure the daemon names with its own D-Bus error (never inferred from text).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Detail {
    AddressConflict,
    /// The host of a join could not be authenticated (RIG-12); keeps exit category 4.
    PeerAuthentication,
    /// A host leave is committed but its cleanup is not finished (C-02); exit status 6.
    LeaveCleanupPending,
    /// PolicyKit refused, and the daemon said why (API 1.10); keeps exit category 4 and kind
    /// `authorization`, and adds `reason` to the JSON error.
    Refused(AuthorizationRefusal),
}

pub(crate) fn format_failure(code: i32, message: &str, json: bool) -> String {
    format_failure_with(code, None, message, json)
}

/// Like `format_failure`, with specific guidance when the daemon named the failure. The exit
/// code (and its category's stable meaning) never changes; only `kind` and the advice do.
pub(crate) fn format_failure_with(
    code: i32,
    detail: Option<Detail>,
    message: &str,
    json: bool,
) -> String {
    let reason = match detail {
        Some(Detail::Refused(refusal)) => Some(refusal.as_str()),
        _ => None,
    };
    let (kind, next_step, help) = match (detail, code) {
        (Some(Detail::Refused(refusal)), _) => (
            "authorization",
            match refusal {
                AuthorizationRefusal::Dismissed => {
                    "The password prompt was closed, so nothing was changed. Run the command \
                     again and enter your password."
                }
                AuthorizationRefusal::NoPrompt => {
                    "This change needs an administrator password, but no password prompt could \
                     be shown here (for example over SSH). Run the same command with sudo."
                }
                AuthorizationRefusal::NotAllowed => {
                    "This account or session is not allowed to make BlueRoute changes. Ask an \
                     administrator, who can run the same command with sudo."
                }
            },
            format!("{GUIDE}#permission-denied"),
        ),
        (Some(Detail::AddressConflict), _) => (
            "address_conflict",
            "This network's private address range is already used on this computer, for example \
             by a VPN, a container network or another network connection. Check `ip -4 route` and \
             change or remove the conflicting network, or choose another BlueRoute address pool; \
             BlueRoute never changes routes it does not own.",
            format!("{GUIDE}#address-conflict"),
        ),
        (Some(Detail::LeaveCleanupPending), _) => (
            "leave_cleanup_pending",
            "The leave is committed, but cleanup is not finished, and this computer will not \
             host the network again (see `blueroute diagnostics show` for the last error). Run \
             `blueroute network leave` again to finish it; BlueRoute also retries automatically. \
             This does not show whether the other computers got the closing message: any that \
             did not see an ordinary connection loss.",
            format!("{GUIDE}#leave-cleanup-pending"),
        ),
        (Some(Detail::PeerAuthentication), _) => (
            "peer_authentication",
            "The host could not be authenticated. Compare the host's `blueroute peer local-key` \
             output with the values you recorded through `blueroute peer set-join-host`, and make \
             sure the host enrolled this computer's key. This is not a local permission problem; \
             do not retry with sudo.",
            format!("{GUIDE}#host-authentication-failed"),
        ),
        (None, code) => match code {
            2 => (
                "usage",
                "Run `blueroute --help` to see supported commands and options.",
                ADMIN_GUIDE.to_owned(),
            ),
            3 => (
                "daemon_unavailable",
                "Check `systemctl status blueroute.service` and the daemon journal.",
                format!("{GUIDE}#the-daemon-is-unavailable-or-reports-unsupported-capability"),
            ),
            4 => (
                "authorization",
                "The operation needs PolicyKit authorization: enter an administrator password \
                 when asked. Where no password prompt can open (for example over SSH), run the \
                 same command with sudo.",
                format!("{GUIDE}#permission-denied"),
            ),
            5 => (
                "unsupported",
                "Check `blueroute capability show`; authenticated network join is not yet enabled.",
                format!("{GUIDE}#the-daemon-is-unavailable-or-reports-unsupported-capability"),
            ),
            _ => (
                "operational",
                "Check `blueroute diagnostics show` and the daemon journal.",
                format!("{GUIDE}#common-failures"),
            ),
        },
    };
    if json {
        // Errors use stderr; successful --json responses still use stdout.
        let mut error = serde_json::json!({
            "kind": kind, "code": code, "message": message, "help": help
        });
        if let Some(reason) = reason {
            error["reason"] = reason.into();
        }
        serde_json::json!({ "ok": false, "error": error }).to_string()
    } else {
        format!("blueroute: {message}\n{next_step}\nGuide: {help}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_have_stable_machine_readable_categories_and_links() {
        for (code, category, path) in [
            (1, "operational", "#common-failures"),
            (2, "usage", "ADMINISTRATOR.md"),
            (3, "daemon_unavailable", "#the-daemon-is-unavailable"),
            (4, "authorization", "#permission-denied"),
            (5, "unsupported", "#the-daemon-is-unavailable"),
        ] {
            let rendered = format_failure(code, "test failure", true);
            let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
            assert_eq!(value["ok"], false);
            assert_eq!(value["error"]["code"], code);
            assert_eq!(value["error"]["kind"], category);
            assert_eq!(value["error"]["message"], "test failure");
            assert!(
                value["error"]["help"].as_str().unwrap().contains(path),
                "{rendered}"
            );
        }
    }

    #[test]
    fn a_named_refusal_keeps_its_category_and_says_what_to_do() {
        for (refusal, advice) in [
            (AuthorizationRefusal::Dismissed, "enter your password"),
            (AuthorizationRefusal::NoPrompt, "with sudo"),
            (AuthorizationRefusal::NotAllowed, "Ask an administrator"),
        ] {
            let json = format_failure_with(4, Some(Detail::Refused(refusal)), "denied", true);
            let value: serde_json::Value = serde_json::from_str(&json).unwrap();
            assert_eq!(value["error"]["code"], 4);
            assert_eq!(value["error"]["kind"], "authorization");
            assert_eq!(value["error"]["reason"], refusal.as_str());
            assert!(
                value["error"]["help"]
                    .as_str()
                    .unwrap()
                    .ends_with("#permission-denied")
            );
            let human = format_failure_with(4, Some(Detail::Refused(refusal)), "denied", false);
            assert!(human.contains(advice), "{human}");
        }
        // Without a code the JSON error keeps exactly its four fields.
        let plain: serde_json::Value =
            serde_json::from_str(&format_failure(4, "denied", true)).unwrap();
        assert!(plain["error"].get("reason").is_none());
    }

    #[test]
    fn messages_are_escaped_as_data_not_json_syntax() {
        let msg = "failure: \"bad\"\\nnot a new field";
        let rendered = format_failure(3, msg, true);
        let parsed: serde_json::Value = serde_json::from_str(&rendered).unwrap();
        assert_eq!(parsed["error"]["message"], msg);
        assert_eq!(parsed["error"].as_object().unwrap().len(), 4);
    }

    #[test]
    fn human_guidance_is_actionable_and_does_not_reclassify_by_message() {
        let denied = format_failure(4, "contains NotSupported", false);
        assert!(denied.contains("PolicyKit"));
        assert!(denied.contains("#permission-denied"));
        let unsupported = format_failure(5, "contains AccessDenied", false);
        assert!(unsupported.contains("authenticated network join is not yet enabled"));
        assert!(!unsupported.contains("#permission-denied"));
        assert!(format_failure(2, "invalid option", false).contains("blueroute --help"));
        // A named address conflict keeps exit category 1 but gets its own kind and advice.
        let conflict = format_failure_with(1, Some(Detail::AddressConflict), "overlap", true);
        let value: serde_json::Value = serde_json::from_str(&conflict).unwrap();
        assert_eq!(value["error"]["code"], 1);
        assert_eq!(value["error"]["kind"], "address_conflict");
        assert!(
            value["error"]["help"]
                .as_str()
                .unwrap()
                .ends_with("#address-conflict")
        );
        let human = format_failure_with(1, Some(Detail::AddressConflict), "overlap", false);
        assert!(human.contains("ip -4 route") && human.contains("never changes routes"));
        // RIG-12: a host that failed authentication keeps exit category 4, but the advice is
        // about the host's key, never PolicyKit.
        let host = format_failure_with(4, Some(Detail::PeerAuthentication), "refused", true);
        let value: serde_json::Value = serde_json::from_str(&host).unwrap();
        assert_eq!(value["error"]["code"], 4);
        assert_eq!(value["error"]["kind"], "peer_authentication");
        assert!(
            value["error"]["help"]
                .as_str()
                .unwrap()
                .ends_with("#host-authentication-failed")
        );
        let pending = format_failure_with(6, Some(Detail::LeaveCleanupPending), "closing", true);
        let value: serde_json::Value = serde_json::from_str(&pending).unwrap();
        assert_eq!(value["error"]["kind"], "leave_cleanup_pending");
        assert_eq!(value["error"]["code"], 6);
        let human = format_failure_with(4, Some(Detail::PeerAuthentication), "refused", false);
        assert!(human.contains("peer local-key") && !human.contains("PolicyKit"));
    }

    /// Words that would claim the closing message reached the other computers (CCR-R2).
    const DELIVERY_CLAIMS: [&str; 4] = ["told", "received", "delivered", "notified"];

    // CCR-R2-03: a pending leave proves the commit and unfinished cleanup, never delivery. The
    // human advice and the guide section the JSON `help` link opens must both say so.
    #[test]
    fn pending_cleanup_advice_claims_the_commit_and_never_delivery() {
        let human = format_failure_with(6, Some(Detail::LeaveCleanupPending), "closing", false);
        assert!(human.contains("The leave is committed, but cleanup is not finished"));
        assert!(human.contains("blueroute network leave") && human.contains("automatically"));
        assert!(human.contains("does not show whether"), "{human}");
        for claim in DELIVERY_CLAIMS {
            assert!(!human.contains(claim), "{claim}: {human}");
        }
        let json = format_failure_with(6, Some(Detail::LeaveCleanupPending), "closing", true);
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let help = value["error"]["help"].as_str().unwrap();
        let anchor = help.rsplit_once('#').unwrap().1;
        assert_eq!(anchor, "leave-cleanup-pending");
        let guide = include_str!("../../../docs/TROUBLESHOOTING.md");
        let section = guide
            .split("\n### ")
            .find(|section| section.starts_with("Leave cleanup pending\n"))
            .expect("the JSON help link names an existing section");
        assert!(section.contains("was committed"), "{section}");
        assert!(section.contains("nothing confirms receipt"), "{section}");
        for claim in ["were told", "was told", "computers were notified"] {
            assert!(!section.contains(claim), "{claim}: {section}");
        }
    }
}
