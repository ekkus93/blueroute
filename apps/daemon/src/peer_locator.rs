//! Untrusted peer locator for P6-004 join (design D2).
//!
//! A BlueRoute advertisement names a network, not a trustworthy host: anyone can broadcast it.
//! The locator therefore only answers "which one BlueZ device should we try to connect to?" and
//! the connection is authenticated afterwards (pinned mutual TLS against the operator-confirmed
//! host). Zero or several candidates fail closed; the locator never picks one silently.

use std::future::Future;
use std::time::{Duration, Instant};

use async_io::Timer;
use blueroute_core::{CoreError, ErrorKind, NetworkId};
use blueroute_linux::{AdapterHandle, BluetoothBackend, BluezBackend, PeerHandle};

use crate::JoinNetworkFuture;

pub trait PeerLocator: Send + Sync {
    /// The single BlueZ device currently advertising `network`.
    fn locate(&self, network: NetworkId) -> JoinNetworkFuture<'_, PeerHandle>;
}

/// Require exactly one distinct candidate. Duplicates (the same device seen twice) collapse.
pub fn select_single_peer(mut peers: Vec<PeerHandle>) -> Result<PeerHandle, CoreError> {
    peers.sort();
    peers.dedup();
    match peers.len() {
        0 => Err(CoreError::new(
            ErrorKind::PanFailure,
            "no nearby device is advertising that BlueRoute network; check that the host is \
             hosting it and in range, then try again. If it is, its Bluetooth controller may \
             not be transmitting the advertisement even though the host reports Healthy: \
             BlueRoute cannot check that from the host",
        )),
        1 => Ok(peers.remove(0)),
        _ => Err(CoreError::new(
            ErrorKind::InvalidState,
            "several nearby devices advertise that BlueRoute network; refusing to guess which is the host",
        )),
    }
}

/// How long a lookup may scan for a host it cannot see yet. With a plain scan, the rig took up to
/// about 40 s to report the host's advertisement, because the controller's duplicate filter
/// passed on only one of the host's advertisements per scan cycle (P6-012). The scan now turns
/// that filter off (`start_network_discovery`).
const LOCATE_SCAN_BUDGET: Duration = Duration::from_secs(30);
/// How often BlueZ's view is read again while scanning.
const LOCATE_POLL: Duration = Duration::from_millis(500);

/// Read the candidates once; if there are none, scan and read again every `poll` until one
/// device (or several) shows up or `budget` runs out. Several candidates are refused at once.
/// The scan, if started here, is always stopped before returning; a failure to stop it is
/// reported only when the lookup itself succeeded.
pub(crate) async fn locate_with_scan<Look, LookFuture, Scan, ScanFuture, Stop, StopFuture>(
    mut look: Look,
    start_scan: Scan,
    stop_scan: Stop,
    budget: Duration,
    poll: Duration,
) -> Result<PeerHandle, CoreError>
where
    Look: FnMut() -> LookFuture,
    LookFuture: Future<Output = Result<Vec<PeerHandle>, CoreError>>,
    Scan: FnOnce() -> ScanFuture,
    ScanFuture: Future<Output = Result<(), CoreError>>,
    Stop: FnOnce() -> StopFuture,
    StopFuture: Future<Output = Result<(), CoreError>>,
{
    let first = look().await?;
    if !first.is_empty() {
        return select_single_peer(first);
    }
    start_scan().await?;
    let deadline = Instant::now() + budget;
    let found = loop {
        match look().await {
            Ok(peers) if !peers.is_empty() => break select_single_peer(peers),
            Ok(_) if Instant::now() >= deadline => break select_single_peer(Vec::new()),
            Ok(_) => Timer::after(poll).await,
            Err(error) => break Err(error),
        };
    };
    let stopped = stop_scan().await;
    match (found, stopped) {
        (Ok(_), Err(error)) => Err(error),
        (found, _) => found,
    }
}

/// Looks at BlueZ's view across powered adapters. If no device advertises the network yet, it
/// runs a network scan (`start_network_discovery`, P6-012) for up to `LOCATE_SCAN_BUDGET` on its
/// own BlueZ connection: a per-client discovery
/// session that changes no networking state, is stopped before returning, and is ended by BlueZ
/// if the daemon goes away. Any device found is still only an untrusted hint (D2).
#[derive(Clone, Copy, Debug, Default)]
pub struct BluezPeerLocator;

async fn powered_adapters(bluez: &BluezBackend) -> Result<Vec<AdapterHandle>, CoreError> {
    let powered: Vec<AdapterHandle> = bluez
        .adapters()
        .await?
        .into_iter()
        .filter(|adapter| adapter.powered)
        .map(|adapter| adapter.handle)
        .collect();
    if powered.is_empty() {
        return Err(CoreError::new(
            ErrorKind::AdapterDisabled,
            "no powered Bluetooth adapter is available to find the network host",
        ));
    }
    Ok(powered)
}

async fn advertising_peers(
    bluez: &BluezBackend,
    adapters: &[AdapterHandle],
    network: NetworkId,
) -> Result<Vec<PeerHandle>, CoreError> {
    let mut candidates = Vec::new();
    for adapter in adapters {
        candidates.extend(
            bluez
                .discovered_network_peers(adapter.clone(), network)
                .await?,
        );
    }
    Ok(candidates)
}

impl PeerLocator for BluezPeerLocator {
    fn locate(&self, network: NetworkId) -> JoinNetworkFuture<'_, PeerHandle> {
        Box::pin(async move {
            let bluez = BluezBackend::connect_system().await?;
            let adapters = powered_adapters(&bluez).await?;
            locate_with_scan(
                || advertising_peers(&bluez, &adapters, network),
                || async {
                    for adapter in &adapters {
                        bluez.start_network_discovery(adapter.clone()).await?;
                    }
                    Ok(())
                },
                || async {
                    let mut result = Ok(());
                    for adapter in &adapters {
                        if let Err(error) = bluez.stop_discovery(adapter.clone()).await {
                            result = Err(error);
                        }
                    }
                    result
                },
                LOCATE_SCAN_BUDGET,
                LOCATE_POLL,
            )
            .await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(path: &str) -> PeerHandle {
        PeerHandle::new(path).unwrap()
    }

    #[test]
    fn exactly_one_distinct_candidate_is_selected() {
        let only = peer("/org/bluez/hci0/dev_AA_00_00_00_00_01");
        assert_eq!(select_single_peer(vec![only.clone()]).unwrap(), only);
        // The same device reported twice is still one device.
        assert_eq!(
            select_single_peer(vec![only.clone(), only.clone()]).unwrap(),
            only
        );
    }

    #[test]
    fn none_is_retryable_and_several_are_refused() {
        let none = select_single_peer(Vec::new()).unwrap_err();
        assert_eq!(none.kind(), ErrorKind::PanFailure);
        // B/C: the text names the silent-controller case a joiner cannot otherwise tell apart.
        assert!(none.message().contains("may not be transmitting"));
        assert!(none.kind().is_retryable_transport_failure());
        let several = select_single_peer(vec![
            peer("/org/bluez/hci0/dev_AA_00_00_00_00_01"),
            peer("/org/bluez/hci0/dev_AA_00_00_00_00_02"),
        ])
        .unwrap_err();
        assert_eq!(several.kind(), ErrorKind::InvalidState);
        assert!(!several.kind().is_retryable_transport_failure());
    }

    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;

    /// Run `locate_with_scan` with scripted lookups; returns the result and the scan calls.
    fn scripted(
        looks: Vec<Result<Vec<PeerHandle>, CoreError>>,
        start: Result<(), CoreError>,
        stop: Result<(), CoreError>,
        budget: Duration,
    ) -> (Result<PeerHandle, CoreError>, Vec<&'static str>, usize) {
        let looks = RefCell::new(VecDeque::from(looks));
        let calls = RefCell::new(Vec::new());
        let reads = Cell::new(0);
        let result = futures_lite::future::block_on(locate_with_scan(
            || {
                reads.set(reads.get() + 1);
                let next = looks.borrow_mut().pop_front().unwrap_or(Ok(Vec::new()));
                async move { next }
            },
            || {
                calls.borrow_mut().push("start");
                async move { start }
            },
            || {
                calls.borrow_mut().push("stop");
                async move { stop }
            },
            budget,
            Duration::from_millis(1),
        ));
        (result, calls.into_inner(), reads.get())
    }

    fn host() -> PeerHandle {
        peer("/org/bluez/hci0/dev_AA_00_00_00_00_01")
    }

    fn other() -> PeerHandle {
        peer("/org/bluez/hci0/dev_AA_00_00_00_00_02")
    }

    #[test]
    fn a_host_already_seen_is_used_without_scanning() {
        let (result, calls, reads) =
            scripted(vec![Ok(vec![host()])], Ok(()), Ok(()), Duration::ZERO);
        assert_eq!(result.unwrap(), host());
        assert!(calls.is_empty());
        assert_eq!(reads, 1);
    }

    #[test]
    fn a_host_not_seen_yet_is_found_by_scanning_and_the_scan_is_stopped() {
        let (result, calls, reads) = scripted(
            vec![Ok(vec![]), Ok(vec![]), Ok(vec![]), Ok(vec![host()])],
            Ok(()),
            Ok(()),
            Duration::from_secs(5),
        );
        assert_eq!(result.unwrap(), host());
        assert_eq!(calls, ["start", "stop"]);
        assert_eq!(reads, 4);
    }

    #[test]
    fn no_host_within_the_budget_is_a_retryable_failure_and_the_scan_is_stopped() {
        let (result, calls, _) = scripted(vec![], Ok(()), Ok(()), Duration::from_millis(20));
        let error = result.unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
        assert_eq!(calls, ["start", "stop"]);
    }

    #[test]
    fn two_hosts_seen_while_scanning_are_refused_at_once() {
        let (result, calls, reads) = scripted(
            vec![Ok(vec![]), Ok(vec![host(), other()])],
            Ok(()),
            Ok(()),
            Duration::from_secs(5),
        );
        assert_eq!(result.unwrap_err().kind(), ErrorKind::InvalidState);
        assert_eq!(calls, ["start", "stop"]);
        assert_eq!(reads, 2);
    }

    #[test]
    fn failures_are_reported_and_a_started_scan_is_always_stopped() {
        // A lookup failure while scanning still stops the scan.
        let (result, calls, _) = scripted(
            vec![
                Ok(vec![]),
                Err(CoreError::new(ErrorKind::BluezUnavailable, "gone")),
            ],
            Ok(()),
            Ok(()),
            Duration::from_secs(5),
        );
        assert_eq!(result.unwrap_err().kind(), ErrorKind::BluezUnavailable);
        assert_eq!(calls, ["start", "stop"]);
        // A scan that cannot start is reported; nothing was started, so nothing is stopped.
        let (result, calls, _) = scripted(
            vec![Ok(vec![])],
            Err(CoreError::new(ErrorKind::AdapterDisabled, "off")),
            Ok(()),
            Duration::from_secs(5),
        );
        assert_eq!(result.unwrap_err().kind(), ErrorKind::AdapterDisabled);
        assert_eq!(calls, ["start"]);
        // A scan that cannot be stopped fails an otherwise good lookup, but never hides the
        // lookup's own failure.
        let stop_failed = || Err(CoreError::new(ErrorKind::BluezUnavailable, "stop"));
        let (result, _, _) = scripted(
            vec![Ok(vec![]), Ok(vec![host()])],
            Ok(()),
            stop_failed(),
            Duration::from_secs(5),
        );
        assert_eq!(result.unwrap_err().kind(), ErrorKind::BluezUnavailable);
        let (result, _, _) = scripted(vec![], Ok(()), stop_failed(), Duration::from_millis(5));
        assert_eq!(result.unwrap_err().kind(), ErrorKind::PanFailure);
    }
}
