//! The host's durable closing intent (C-02).
//!
//! A host leave is transactional: after every check that can fail has passed, the host writes
//! this intent. That write is the commit point. From then on the leave can be finished but never
//! cancelled: connected clients are sent a best-effort closing message (nothing waits for or
//! confirms its receipt), and nothing restores hosting for that network (not a failed save, not
//! the maintenance tick, not a restart). Unfinished cleanup is resumed from this record.
//!
//! The intent lives beside the membership file in its own owner-only record, modelled on
//! `pending-join-v1`, so the v3 membership schema is unchanged. It is scoped to one `NetworkId`.
//! An empty body means no intent.
//!
//! The same directory holds the leave's preparation record (`leave-prepared-v1`, CCR-R1): the
//! durable proof, written before anything suppresses the membership role, that this node hosted
//! the network it is about to close. See `docs/CCR-R1-DURABLE-CLOSURE-DESIGN.md`.

use std::fs::File;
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
const PREPARED_FILE_NAME: &str = "leave-prepared-v1";
const PREPARED_HEADER: &str = "BLUEROUTE_LEAVE_PREPARED_V1";
const PREPARED_MAX_BYTES: usize = 512;
/// The only prior role a preparation records: a leave is prepared only by a host.
const PREPARED_PRIOR_ROLE: &str = "host";

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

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
        Self {
            network,
            committed_unix_ms: now_unix_ms(),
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

/// A prepared, not yet committed, host leave (CCR-R1 design, section 3): this node hosted
/// `network` when the leave began. With no commit record beside it, it means the leave was
/// interrupted or refused and is rolled back; it never authorizes closing anything.
///
/// Format: header `BLUEROUTE_LEAVE_PREPARED_V1`, then at most one line `<network>\thost\t<ms>`.
/// The header alone means no preparation, which is how the record is retired. Anything else
/// (another version, another role, a zero network, extra fields or lines, more than 512 bytes)
/// is invalid: it is refused and kept, never rewritten.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PreparedLeave {
    pub(crate) network: NetworkId,
    pub(crate) prepared_unix_ms: u64,
}

impl PreparedLeave {
    pub(crate) fn new(network: NetworkId) -> Self {
        Self {
            network,
            prepared_unix_ms: now_unix_ms(),
        }
    }
}

/// Test-only faults: the next saves of a kind fail without touching the file while set.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct SaveFaults {
    /// Writing a commit record.
    pub(crate) commit: std::sync::atomic::AtomicBool,
    /// Writing a preparation record.
    pub(crate) prepare: std::sync::atomic::AtomicBool,
    /// Retiring a preparation record.
    pub(crate) clear_prepared: std::sync::atomic::AtomicBool,
    /// Writing a commit record replaces the file, then reports an error.
    pub(crate) commit_lands: std::sync::atomic::AtomicBool,
    /// Clearing a commit record.
    pub(crate) clear_commit: std::sync::atomic::AtomicBool,
    /// The leave's membership role guard (checked by the leave in `single_star`).
    pub(crate) guard: std::sync::atomic::AtomicBool,
    /// The guard write replaces the membership file, then reports an error.
    pub(crate) guard_lands: std::sync::atomic::AtomicBool,
    /// The final `NotMember` save replaces the membership file, then reports an error.
    pub(crate) final_lands: std::sync::atomic::AtomicBool,
    /// Clearing a commit record replaces the file, then reports an error.
    pub(crate) clear_commit_lands: std::sync::atomic::AtomicBool,
}

/// Test-only: called after every durable write of a host leave, with what was written, so a
/// test can copy the state directory there and restart from it as if the machine had stopped.
#[cfg(test)]
pub(crate) type WriteObserver = Box<dyn Fn(&'static str) + Send>;

#[cfg(test)]
pub(crate) fn injected(fault: &std::sync::atomic::AtomicBool) -> Result<(), CoreError> {
    if fault.load(std::sync::atomic::Ordering::SeqCst) {
        return Err(CoreError::new(
            ErrorKind::PersistenceError,
            "injected closing-store fault",
        ));
    }
    Ok(())
}

pub(crate) struct ClosingStore {
    secrets: SecretFileStore,
    #[cfg(test)]
    pub(crate) faults: SaveFaults,
    #[cfg(test)]
    pub(crate) observer: std::sync::Mutex<Option<WriteObserver>>,
}

impl ClosingStore {
    pub(crate) fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            secrets: SecretFileStore::new(directory),
            #[cfg(test)]
            faults: SaveFaults::default(),
            #[cfg(test)]
            observer: std::sync::Mutex::new(None),
        }
    }

    /// A durable write of the leave transaction completed (test observer only).
    pub(crate) fn observe(&self, _what: &'static str) {
        #[cfg(test)]
        if let Some(observer) = self
            .observer
            .lock()
            .ok()
            .as_deref()
            .and_then(Option::as_ref)
        {
            observer(_what);
        }
    }

    /// Make the owner-only record directory exist durably: create it if absent, then `fsync`
    /// the state directory that holds it, so a crash cannot lose the directory entry together
    /// with the records written into it.
    pub(crate) fn make_durable(&self) -> Result<(), CoreError> {
        // Loading creates the directory (owner-only) when it is absent.
        self.secrets.load(PREPARED_FILE_NAME)?;
        let parent = self
            .secrets
            .directory()
            .parent()
            .ok_or_else(|| invalid("closing record directory has no parent"))?;
        File::open(parent)
            .and_then(|directory| directory.sync_all())
            .map_err(|error| {
                CoreError::with_diagnostic(
                    ErrorKind::PersistenceError,
                    "failed to sync the BlueRoute state directory",
                    error.to_string(),
                )
            })
    }

    pub(crate) fn load_prepared(&self) -> Result<Option<PreparedLeave>, CoreError> {
        let Some(bytes) = self.secrets.load(PREPARED_FILE_NAME)? else {
            return Ok(None);
        };
        if bytes.expose().len() > PREPARED_MAX_BYTES {
            return Err(invalid("leave preparation record exceeds size limit"));
        }
        let document = std::str::from_utf8(bytes.expose())
            .map_err(|_| invalid("leave preparation record is not valid UTF-8"))?;
        let mut lines = document.lines();
        if lines.next() != Some(PREPARED_HEADER) {
            return Err(invalid(
                "missing or unsupported leave preparation record version",
            ));
        }
        let Some(record) = lines.next() else {
            return Ok(None);
        };
        if lines.next().is_some() {
            return Err(invalid("leave preparation holds more than one record"));
        }
        let mut fields = record.split('\t');
        let network = parse_network(fields.next(), "leave preparation")?;
        if fields.next() != Some(PREPARED_PRIOR_ROLE) {
            return Err(invalid("leave preparation does not record a host role"));
        }
        let prepared_unix_ms = fields
            .next()
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| invalid("invalid leave preparation time"))?;
        if fields.next().is_some() {
            return Err(invalid("unexpected leave preparation fields"));
        }
        Ok(Some(PreparedLeave {
            network,
            prepared_unix_ms,
        }))
    }

    /// Write a preparation, or retire it with `None`. Never called over an invalid record.
    pub(crate) fn save_prepared(&self, prepared: Option<&PreparedLeave>) -> Result<(), CoreError> {
        #[cfg(test)]
        injected(match prepared {
            Some(_) => &self.faults.prepare,
            None => &self.faults.clear_prepared,
        })?;
        let mut text = String::from(PREPARED_HEADER);
        text.push('\n');
        if let Some(prepared) = prepared {
            text.push_str(&format!(
                "{}\t{PREPARED_PRIOR_ROLE}\t{}\n",
                prepared.network, prepared.prepared_unix_ms
            ));
        }
        self.secrets
            .save(PREPARED_FILE_NAME, &Secret::new(text.into_bytes()))?;
        self.observe(if prepared.is_some() {
            "preparation"
        } else {
            "preparation retired"
        });
        Ok(())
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
        let network = parse_network(fields.next(), "closing record")?;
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
        #[cfg(test)]
        injected(match intent {
            Some(_) => &self.faults.commit,
            None => &self.faults.clear_commit,
        })?;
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
            .save(FILE_NAME, &Secret::new(text.into_bytes()))?;
        self.observe(if intent.is_some() {
            "closing record"
        } else {
            "closing record cleared"
        });
        #[cfg(test)]
        injected(match intent {
            Some(_) => &self.faults.commit_lands,
            None => &self.faults.clear_commit_lands,
        })?;
        Ok(())
    }
}

fn parse_network(field: Option<&str>, record: &str) -> Result<NetworkId, CoreError> {
    let network: NetworkId = field.and_then(|value| value.parse().ok()).ok_or_else(|| {
        CoreError::new(
            ErrorKind::PersistenceError,
            format!("invalid {record} network identity"),
        )
    })?;
    if network == NetworkId::from_bytes([0; 16]) {
        return Err(CoreError::new(
            ErrorKind::PersistenceError,
            format!("{record} has a zero network identity"),
        ));
    }
    Ok(network)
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

    /// CCF-INTEGRATION-02: the exact bytes of `closing-host-v1`. The C-02 daemon (`b5d7b41`)
    /// writes and reads this format, and an older reader after a downgrade depends on it, so
    /// any change to it must fail here and be checked against that reader.
    #[test]
    fn the_closing_record_keeps_the_bytes_the_c02_daemon_reads_and_writes() {
        let (dir, store) = store();
        let path = dir.path().join("closing").join(FILE_NAME);
        let id = "07070707070707070707070707070707";
        let intent = ClosingIntent {
            network: NetworkId::from_bytes([7; 16]),
            committed_unix_ms: 1_765_600_000_000,
            attempts: 2,
            last_error: Some("stop failed".to_owned()),
        };
        store.save(Some(&intent)).unwrap();
        let expected = format!("BLUEROUTE_CLOSING_HOST_V1\n{id}\t1765600000000\t2\tstop failed\n");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
        store.save(None).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "BLUEROUTE_CLOSING_HOST_V1\n"
        );
        // A fresh commit as the C-02 daemon writes it: no attempts and an empty error field.
        std::fs::write(&path, format!("BLUEROUTE_CLOSING_HOST_V1\n{id}\t1\t0\t\n")).unwrap();
        let loaded = store.load().unwrap().unwrap();
        assert_eq!(loaded.network, NetworkId::from_bytes([7; 16]));
        assert_eq!((loaded.committed_unix_ms, loaded.attempts), (1, 0));
        assert_eq!(loaded.last_error, None);
    }

    /// CCF-INTEGRATION-02: the exact bytes of `leave-prepared-v1`. No earlier daemon reads it;
    /// it is fixed so that a later reader can rely on it the same way.
    #[test]
    fn the_preparation_record_format_is_fixed() {
        let (dir, store) = store();
        let path = dir.path().join("closing").join(PREPARED_FILE_NAME);
        let prepared = PreparedLeave {
            network: NetworkId::from_bytes([7; 16]),
            prepared_unix_ms: 1_765_600_000_000,
        };
        store.save_prepared(Some(&prepared)).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "BLUEROUTE_LEAVE_PREPARED_V1\n07070707070707070707070707070707\thost\t1765600000000\n"
        );
        store.save_prepared(None).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "BLUEROUTE_LEAVE_PREPARED_V1\n"
        );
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
    fn a_preparation_round_trips_beside_an_intent_and_retiring_it_leaves_none() {
        let (_dir, store) = store();
        assert_eq!(store.load_prepared().unwrap(), None);
        store.make_durable().unwrap();
        let prepared = PreparedLeave::new(NetworkId::from_bytes([3; 16]));
        store.save_prepared(Some(&prepared)).unwrap();
        let intent = ClosingIntent::new(NetworkId::from_bytes([3; 16]));
        store.save(Some(&intent)).unwrap();
        assert_eq!(store.load_prepared().unwrap(), Some(prepared));
        assert_eq!(store.load().unwrap(), Some(intent));
        store.save_prepared(None).unwrap();
        assert_eq!(store.load_prepared().unwrap(), None);
        assert!(store.load().unwrap().is_some());
    }

    #[test]
    fn malformed_preparations_are_refused_rather_than_ignored() {
        let (dir, store) = store();
        let secrets = SecretFileStore::new(dir.path().join("closing"));
        let id = NetworkId::from_bytes([1; 16]);
        for body in [
            "BLUEROUTE_LEAVE_PREPARED_V2\n".to_owned(),
            format!("{HEADER}\n{id}\t1\t0\t\n"),
            format!("{PREPARED_HEADER}\nnot-a-network\thost\t1\n"),
            format!("{PREPARED_HEADER}\n{id}\tclient\t1\n"),
            format!("{PREPARED_HEADER}\n{id}\t\t1\n"),
            format!("{PREPARED_HEADER}\n{id}\thost\tx\n"),
            format!("{PREPARED_HEADER}\n{id}\thost\n"),
            format!("{PREPARED_HEADER}\n{id}\thost\t1\textra\n"),
            format!("{PREPARED_HEADER}\n{id}\thost\t1\n{id}\thost\t1\n"),
            format!(
                "{PREPARED_HEADER}\n{}\thost\t1\n",
                NetworkId::from_bytes([0; 16])
            ),
            format!(
                "{PREPARED_HEADER}\n{id}\thost\t1\n{}",
                " ".repeat(PREPARED_MAX_BYTES)
            ),
        ] {
            secrets
                .save(PREPARED_FILE_NAME, &Secret::new(body.clone().into_bytes()))
                .unwrap();
            assert!(store.load_prepared().is_err(), "accepted {body:?}");
        }
        // A preparation never stands in for the commit record, nor the reverse.
        secrets
            .save(
                FILE_NAME,
                &Secret::new(format!("{PREPARED_HEADER}\n{id}\thost\t1\n").into_bytes()),
            )
            .unwrap();
        assert!(store.load().is_err());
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
