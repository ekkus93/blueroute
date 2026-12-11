//! `blueroute diagnostics export`: a redacted support bundle for bug reports (P13-009). The
//! bundle itself (what it holds, its redaction and the private, never-overwriting write) is shared
//! with the desktop app in `blueroute_client::support_bundle`.
use std::path::Path;

use blueroute_client::BlueRouteClient;
use blueroute_client::support_bundle::{REVIEW_NOTE, collect_redacted, write_new};
use serde_json::json;

use super::failure::CliFailure;

pub(super) fn export(
    client: &BlueRouteClient,
    path: &Path,
    json: bool,
) -> Result<String, CliFailure> {
    let bundle = futures_lite::future::block_on(collect_redacted(
        client,
        "blueroute",
        env!("CARGO_PKG_VERSION"),
    ));
    write_new(path, &bundle).map_err(|error| {
        CliFailure::from(if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!(
                "{} already exists; choose another file name",
                path.display()
            )
        } else {
            format!("cannot write {}: {error}", path.display())
        })
    })?;
    if json {
        Ok(json!({"path": path.display().to_string(), "redacted": true}).to_string())
    } else {
        Ok(format!("Wrote {}.\n{REVIEW_NOTE}", path.display()))
    }
}
