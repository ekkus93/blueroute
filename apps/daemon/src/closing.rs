//! The host's durable closing intent (C-02).
//!
//! A host leave is transactional: after every check that can fail has passed, the host writes
//! this intent. That write is the commit point. From then on the leave can be finished but never
//! cancelled: clients are told the network closed, and nothing restores hosting for that network
//! (not a failed save, not the maintenance tick, not a restart). Unfinished cleanup is resumed
//! from this record.
//!
//! The intent lives beside the membership file in its own owner-only record, modelled on
//! `pending-join-v1`, so the v3 membership schema is unchanged. It is scoped to one `NetworkId`.
//! An empty body means no intent.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use blueroute_core::{CoreError, ErrorKind, NetworkId, Secret};
use blueroute_linux::SecretFileStore;

/// Directory (beside the membership file) that holds the closing record.
pub(crate) const CLOSING_DIRECTORY: &str = "closing-host";
const FILE_NAME: &str = "closing-host-v1";
const HEADER: &str = "BLUEROUTE_CLOSING_HOST_V1";
const MAX_BYTES: usize = 1024;
const MAX_ERROR_CHARS: usize = 200;

/// The committed decision to close one hosted network.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ClosingIntent {
    pub(crate) network: NetworkId,
    pub(crate) committed_unix_ms: u64,
    /// Finishing attempts that failed since the commit.
    pub(crate) attempts: u32,
    /// What the last failed attempt reported, single line and bounded; never a secret.
    pub(crate) last_error: Option<String>,
}

impl ClosingIntent {
    pub(crate) fn new(network: NetworkId) -> Self {
        let committed_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
            });
        Self {
            network,
            committed_unix_ms,
            attempts: 0,
            last_error: None,
        }
    }

    /// Record one failed finishing attempt.
    pub(crate) fn failed(&mut self, error: &CoreError) {
        self.attempts = self.attempts.saturating_add(1);
        let text = match error.diagnostic() {
            Some(detail) => format!("{}: {detail}", error.message()),
            None => error.message().to_owned(),
        };
        self.last_error = Some(single_line(&text));
    }

    /// How long to wait before the next unattended retry: the 15 s maintenance tick doubles up
    /// to five minutes.
    pub(crate) fn backoff(&self) -> Duration {
        let steps = self.attempts.saturating_sub(1).min(5);
        Duration::from_secs(15 * (1_u64 << steps)).min(Duration::from_secs(300))
    }
}

fn single_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_ERROR_CHARS)
        .collect()
}

/// Tells the clients of a committed closure. Implemented by the control worker's peer board; a
/// leave on a node without one simply has nobody to tell.
pub(crate) trait ClosureAnnouncer: Send + Sync {
    /// The closure of `network` is committed: refuse new client admissions for it.
    fn begin(&self, network: NetworkId);
    /// Tell the connected clients, bounded. Informational: the outcome never changes the commit.
    fn announce(
        &self,
        network: NetworkId,
    ) -> Pin<Box<dyn Future<Output = crate::control_worker::CloseOutcome> + Send + '_>>;
    /// The closure is complete.
    fn finished(&self, network: NetworkId);
}

pub(crate) struct ClosingStore {
    secrets: SecretFileStore,
}

impl ClosingStore {
    pub(crate) fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            secrets: SecretFileStore::new(directory),
        }
    }

    pub(crate) fn load(&self) -> Result<Option<ClosingIntent>, CoreError> {
        let Some(bytes) = self.secrets.load(FILE_NAME)? else {
            return Ok(None);
        };
        if bytes.expose().len() > MAX_BYTES {
            return Err(invalid("closing record exceeds size limit"));
        }
        let document = std::str::from_utf8(bytes.expose())
            .map_err(|_| invalid("closing record is not valid UTF-8"))?;
        let mut lines = document.lines();
        if lines.next() != Some(HEADER) {
            return Err(invalid("missing or unsupported closing record version"));
        }
        let Some(record) = lines.next() else {
            return Ok(None);
        };
        if lines.next().is_some() {
            return Err(invalid("closing record holds more than one record"));
        }
        let mut fields = record.split('\t');
        let network: NetworkId = fields
            .next()
            .ok_or_else(|| invalid("missing closing network identity"))?
            .parse()
            .map_err(|_| invalid("invalid closing network identity"))?;
        if network == NetworkId::from_bytes([0; 16]) {
            return Err(invalid("closing record has a zero network identity"));
        }
        let committed_unix_ms = fields
            .next()
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| invalid("invalid closing commit time"))?;
        let attempts = fields
            .next()
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| invalid("invalid closing attempt count"))?;
        let last_error = fields
            .next()
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        if fields.next().is_some() {
            return Err(invalid("unexpected closing record fields"));
        }
        Ok(Some(ClosingIntent {
            network,
            committed_unix_ms,
            attempts,
            last_error,
        }))
    }

    pub(crate) fn save(&self, intent: Option<&ClosingIntent>) -> Result<(), CoreError> {
        let mut text = String::from(HEADER);
        text.push('\n');
        if let Some(intent) = intent {
            text.push_str(&format!(
                "{}\t{}\t{}\t{}\n",
                intent.network,
                intent.committed_unix_ms,
                intent.attempts,
                intent
                    .last_error
                    .as_deref()
                    .map(single_line)
                    .unwrap_or_default()
            ));
        }
        self.secrets
            .save(FILE_NAME, &Secret::new(text.into_bytes()))
    }
}

fn invalid(message: &'static str) -> CoreError {
    CoreError::new(ErrorKind::PersistenceError, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, ClosingStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = ClosingStore::new(dir.path().join("closing"));
        (dir, store)
    }

    #[test]
    fn an_intent_round_trips_and_clearing_it_leaves_no_intent() {
        let (_dir, store) = store();
        assert_eq!(store.load().unwrap(), None);
        let mut intent = ClosingIntent::new(NetworkId::from_bytes([3; 16]));
        store.save(Some(&intent)).unwrap();
        assert_eq!(store.load().unwrap(), Some(intent.clone()));
        intent.failed(&CoreError::with_diagnostic(
            ErrorKind::PanFailure,
            "stop failed",
            "line one\nline two\ttab",
        ));
        store.save(Some(&intent)).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.attempts, 1);
        assert_eq!(
            loaded.last_error.as_deref(),
            Some("stop failed: line one line two tab")
        );
        store.save(None).unwrap();
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn malformed_records_are_refused_rather_than_ignored() {
        let (dir, store) = store();
        let secrets = SecretFileStore::new(dir.path().join("closing"));
        for body in [
            "WRONG\n".to_owned(),
            format!("{HEADER}\nnot-a-network\t1\t0\t\n"),
            format!(
                "{HEADER}\n{}\t1\t0\t\nextra\n",
                NetworkId::from_bytes([1; 16])
            ),
            format!("{HEADER}\n{}\tx\t0\t\n", NetworkId::from_bytes([1; 16])),
            format!("{HEADER}\n{}\t1\t0\t\t\n", NetworkId::from_bytes([1; 16])),
            format!("{HEADER}\n{}\t1\t0\t\n", NetworkId::from_bytes([0; 16])),
            format!("{HEADER}\n{}", "x".repeat(MAX_BYTES + 1)),
        ] {
            secrets
                .save(FILE_NAME, &Secret::new(body.clone().into_bytes()))
                .unwrap();
            assert!(store.load().is_err(), "accepted {body:?}");
        }
    }

    #[test]
    fn backoff_grows_from_the_tick_to_five_minutes() {
        let mut intent = ClosingIntent::new(NetworkId::from_bytes([3; 16]));
        let error = CoreError::new(ErrorKind::PanFailure, "x");
        let mut waits = Vec::new();
        for _ in 0..8 {
            intent.failed(&error);
            waits.push(intent.backoff().as_secs());
        }
        assert_eq!(waits, [15, 30, 60, 120, 240, 300, 300, 300]);
    }
}
