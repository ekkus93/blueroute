//! Redacted support bundles for bug reports (P13-009), shared by the CLI and the desktop app so
//! both write the same file. A bundle holds the daemon's read-only answers only, with IDs, names,
//! Bluetooth addresses and keys replaced by placeholders. It is written only when the user asks,
//! readable by its owner only, and never over an existing file.
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use blueroute_protocol::support_bundle::{SUPPORT_BUNDLE_FORMAT, redact};
use blueroute_protocol::{Command, Response};
use serde_json::{Map, Value, json};

use crate::BlueRouteClient;

/// What a bundle contains, said to the user before they share it.
pub const REVIEW_NOTE: &str = "It holds BlueRoute's status, diagnostics, networks, devices and \
connection state. IDs, names, Bluetooth addresses and keys were replaced with placeholders; \
versions, health and the IP addresses on BlueRoute's own interfaces were kept. Read it before \
you share it.";

fn unix_seconds(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// Ask the daemon for everything a bundle holds and redact it. `app` and `app_version` name the
/// front end that made it. A section the daemon could not answer is listed under `unavailable`
/// with the reason, so one failure never loses the rest.
pub async fn collect_redacted(client: &BlueRouteClient, app: &str, app_version: &str) -> Value {
    let mut bundle = Map::new();
    let mut unavailable = Map::new();
    bundle.insert("format".to_owned(), json!(SUPPORT_BUNDLE_FORMAT));
    bundle.insert("app".to_owned(), json!(app));
    bundle.insert("app_version".to_owned(), json!(app_version));
    bundle.insert(
        "created_unix_seconds".to_owned(),
        json!(unix_seconds(SystemTime::now())),
    );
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
    let mut bundle = Value::Object(bundle);
    redact(&mut bundle);
    bundle
}

/// Write `bundle` to a new file at `path`, readable by its owner only. An existing file is never
/// replaced: that fails with [`io::ErrorKind::AlreadyExists`].
pub fn write_new(path: &Path, bundle: &Value) -> io::Result<()> {
    let text = serde_json::to_string_pretty(bundle).map_err(io::Error::other)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    file.write_all(b"\n")
}

/// How many numbered names `save_new_in` tries before giving up.
const SAVE_NAME_ATTEMPTS: u32 = 100;

/// Write `bundle` to a new owner-only file in `directory`, named by `timestamped_file_name`. An
/// existing file is never replaced; a number is added to the name instead. Returns the path.
pub fn save_new_in(directory: &Path, bundle: &Value, now: SystemTime) -> io::Result<PathBuf> {
    let name = timestamped_file_name(now);
    let stem = name.trim_end_matches(".json");
    for attempt in 1..=SAVE_NAME_ATTEMPTS {
        let path = if attempt == 1 {
            directory.join(&name)
        } else {
            directory.join(format!("{stem}-{attempt}.json"))
        };
        match write_new(&path, bundle) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "every support bundle name in this folder is taken",
    ))
}

/// A file name that sorts by time, in UTC and saying so (a local clock may read differently):
/// `blueroute-support-2026-12-11-134205-UTC.json`.
pub fn timestamped_file_name(now: SystemTime) -> String {
    let seconds = unix_seconds(now);
    let (year, month, day) = civil_from_days(seconds / 86_400);
    let of_day = seconds % 86_400;
    format!(
        "blueroute-support-{year:04}-{month:02}-{day:02}-{:02}{:02}{:02}-UTC.json",
        of_day / 3_600,
        of_day % 3_600 / 60,
        of_day % 60
    )
}

/// Days since 1970-01-01 to a (year, month, day) date in the proleptic Gregorian calendar
/// (Howard Hinnant's `civil_from_days`, for non-negative day counts).
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    use super::*;

    #[test]
    fn an_existing_file_is_never_overwritten_and_a_new_one_is_private() {
        let directory =
            std::env::temp_dir().join(format!("blueroute-support-bundle-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("bundle.json");
        let _ = std::fs::remove_file(&path);
        write_new(&path, &json!({"a": 1})).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let error = write_new(&path, &json!({"a": 2})).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{\n  \"a\": 1\n}\n"
        );
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn file_names_carry_the_utc_date_and_time() {
        let at = |seconds| UNIX_EPOCH + Duration::from_secs(seconds);
        assert_eq!(
            timestamped_file_name(at(0)),
            "blueroute-support-1970-01-01-000000-UTC.json"
        );
        // 2026-12-11 13:42:05 UTC.
        assert_eq!(
            timestamped_file_name(at(1_796_996_525)),
            "blueroute-support-2026-12-11-134205-UTC.json"
        );
        // A leap day, and the last second of a year.
        assert_eq!(
            timestamped_file_name(at(1_709_164_800)),
            "blueroute-support-2024-02-29-000000-UTC.json"
        );
        assert_eq!(
            timestamped_file_name(at(1_798_761_599)),
            "blueroute-support-2026-12-31-235959-UTC.json"
        );
    }
}
