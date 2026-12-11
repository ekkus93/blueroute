//! `blueroute diagnostics export`: a redacted support bundle for bug reports (P13-009). It
//! holds the daemon's read-only answers only; nothing is written unless the user asked, the file
//! is readable by its owner only, and an existing file is never overwritten.
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use blueroute_client::BlueRouteClient;
use blueroute_protocol::support_bundle::{SUPPORT_BUNDLE_FORMAT, redact};
use blueroute_protocol::{Command, Response};
use serde_json::{Map, Value, json};

use super::failure::CliFailure;

/// What the bundle contains, said to the user before they share it.
pub(super) const REVIEW_NOTE: &str = "It holds BlueRoute's status, diagnostics, networks, \
devices and connection state. IDs, names, Bluetooth addresses and keys were replaced with \
placeholders; versions, health and the IP addresses on BlueRoute's own interfaces were kept. \
Read it before you share it.";

async fn collect(client: &BlueRouteClient) -> Value {
    let mut bundle = Map::new();
    let mut unavailable = Map::new();
    bundle.insert("format".to_owned(), json!(SUPPORT_BUNDLE_FORMAT));
    bundle.insert("cli_version".to_owned(), json!(env!("CARGO_PKG_VERSION")));
    let created = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    bundle.insert("created_unix_seconds".to_owned(), json!(created));
    bundle.insert("redacted".to_owned(), json!(true));

    match client.status().await {
        Ok(status) => {
            let value =
                serde_json::to_value(status).unwrap_or_else(|error| json!(error.to_string()));
            bundle.insert("status".to_owned(), value);
        }
        Err(error) => {
            unavailable.insert("status".to_owned(), json!(error.to_string()));
        }
    }
    let sections = [
        ("diagnostics", Command::GetDiagnostics),
        ("networks", Command::ListNetworks),
        ("nodes", Command::ListNodes),
        ("client_link", Command::GetClientLink),
    ];
    for (section, command) in sections {
        let value = match client.request(&command).await {
            Ok(Response::Diagnostics(snapshot)) => serde_json::to_value(snapshot),
            Ok(Response::Networks(networks)) => serde_json::to_value(networks),
            Ok(Response::Nodes(nodes)) => serde_json::to_value(nodes),
            Ok(Response::ClientLink(link)) => serde_json::to_value(link),
            Ok(_) => {
                unavailable.insert(section.to_owned(), json!("unexpected response"));
                continue;
            }
            Err(error) => {
                unavailable.insert(section.to_owned(), json!(error.to_string()));
                continue;
            }
        };
        match value {
            Ok(value) => {
                bundle.insert(section.to_owned(), value);
            }
            Err(error) => {
                unavailable.insert(section.to_owned(), json!(error.to_string()));
            }
        }
    }
    bundle.insert("unavailable".to_owned(), Value::Object(unavailable));
    Value::Object(bundle)
}

/// Write `bundle` to a new file at `path`, readable by its owner only.
fn write_new(path: &Path, bundle: &Value) -> Result<(), CliFailure> {
    let text = serde_json::to_string_pretty(bundle)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| {
            let message = if error.kind() == std::io::ErrorKind::AlreadyExists {
                format!(
                    "{} already exists; choose another file name",
                    path.display()
                )
            } else {
                format!("cannot create {}: {error}", path.display())
            };
            CliFailure::from(message)
        })?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.write_all(b"\n"))
        .map_err(|error| CliFailure::from(format!("cannot write {}: {error}", path.display())))
}

pub(super) fn export(
    client: &BlueRouteClient,
    path: &Path,
    json: bool,
) -> Result<String, CliFailure> {
    let mut bundle = futures_lite::future::block_on(collect(client));
    redact(&mut bundle);
    write_new(path, &bundle)?;
    if json {
        Ok(json!({"path": path.display().to_string(), "redacted": true}).to_string())
    } else {
        Ok(format!("Wrote {}.\n{REVIEW_NOTE}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_existing_file_is_never_overwritten_and_a_new_one_is_private() {
        let directory =
            std::env::temp_dir().join(format!("blueroute-support-bundle-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("bundle.json");
        let _ = std::fs::remove_file(&path);
        write_new(&path, &json!({"a": 1})).unwrap();
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let error = write_new(&path, &json!({"a": 2})).unwrap_err();
        assert!(
            error.message.contains("already exists"),
            "{}",
            error.message
        );
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{\n  \"a\": 1\n}\n"
        );
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
