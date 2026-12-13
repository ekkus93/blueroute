//! P13 daemon-owned live capability health observation and running host check.
//!
//! The capability probe is read-only. When given the network operations, each tick also
//! re-asserts a persisted hosted network from observed service state (P13-001/002/003); it
//! never infers authenticated peer state. Joined clients are the reconnector's job (P6-010).
//!
//! The check is one long-running desired-vs-observed loop (P13-001): it runs as soon as BlueZ or
//! NetworkManager restarts or reports a change that could affect the host (see
//! `watch_host_changes`), and every `HEALTH_RECHECK_INTERVAL` in case a notice is lost.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use blueroute_core::{CoreError, HealthLevel, NodeCapabilities};
use blueroute_linux::{SystemCapabilityProbe, SystemCapabilityReport, SystemSupportLevel};
use blueroute_protocol::{DiagnosticAdapter, SystemDiagnosticMetadata};
use futures_lite::future;

use crate::{DaemonService, NetworkOperations};

const HEALTH_RECHECK_INTERVAL: Duration = Duration::from_secs(15);

/// How long a burst of change notices is gathered before one check is asked for: a service
/// restart or a profile edit sends many signals, and they need one check, not one each.
pub const HOST_CHANGE_SETTLE: Duration = Duration::from_secs(1);

/// Where change notices come from: `blueroute_linux::HostChanges` in the daemon, a fake in tests.
pub trait HostChangeSource {
    /// Wait for the next change that counts.
    fn next_change(&mut self) -> Result<(), CoreError>;
    /// Drop the notices already delivered.
    fn drain(&mut self) -> Result<(), CoreError>;
}

/// Ask for one host check per burst of change notices, until the subscription fails. A notice
/// only wakes the check early; what the check does still comes from observing the services, so
/// a lost, late or forged-looking notice cannot change the outcome, only its timing.
pub fn watch_host_changes(
    source: &mut dyn HostChangeSource,
    wake: &dyn Fn(),
    settle: Duration,
) -> CoreError {
    loop {
        if let Err(error) = source.next_change() {
            return error;
        }
        thread::sleep(settle);
        if let Err(error) = source.drain() {
            return error;
        }
        wake();
    }
}

/// Convert only locally probed Linux metadata into the shared diagnostic
/// representation. No remote peer claim or previously cached adapter is used.
pub fn system_diagnostics_from_report(report: &SystemCapabilityReport) -> SystemDiagnosticMetadata {
    SystemDiagnosticMetadata {
        // A hardware-test build must never be mistaken for a release in diagnostics.
        daemon_version: if crate::EXPERIMENTAL_JOIN {
            concat!(env!("CARGO_PKG_VERSION"), "+experimental-join").to_owned()
        } else {
            env!("CARGO_PKG_VERSION").to_owned()
        },
        platform: "Linux".to_owned(),
        kernel_release: report.kernel_release.clone(),
        bluez_version: report.bluez_version.clone(),
        network_backend_version: report.network_backend_version.clone(),
        adapters: report
            .controllers
            .iter()
            .map(|adapter| DiagnosticAdapter {
                id: adapter.handle.clone(),
                powered: adapter.powered,
                address: adapter.address.clone(),
                driver: adapter.driver.clone(),
            })
            .collect(),
    }
}

/// Owns the background capability monitor for the lifetime of the daemon.
/// Drop requests shutdown and wakes any parked monitor thread.
pub struct DaemonHealthWorker {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl DaemonHealthWorker {
    /// A handle that runs the next check now instead of at the end of the interval, as after the
    /// computer wakes from sleep (P13-005).
    pub fn waker(&self) -> Option<thread::Thread> {
        self.thread.as_ref().map(|thread| thread.thread().clone())
    }
}

impl Drop for DaemonHealthWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }
}

/// Start a read-only poll of live service and adapter availability. No
/// capabilities from remote Bluetooth advertisements are trusted.
pub fn spawn_daemon_capability_health_worker(
    service: DaemonService,
    probe: SystemCapabilityProbe,
    startup_reconciled: bool,
) -> std::io::Result<DaemonHealthWorker> {
    spawn_daemon_runtime_worker(service, probe, startup_reconciled, None)
}

/// The capability monitor plus, on every tick, the running host check (P13-001/002/003): a
/// persisted hosted network is re-asserted from observed service state, so a BlueZ or
/// NetworkManager restart is repaired without restarting BlueRoute and health reports the
/// truth while it is not.
pub fn spawn_daemon_runtime_worker(
    service: DaemonService,
    probe: SystemCapabilityProbe,
    startup_reconciled: bool,
    host: Option<Arc<dyn NetworkOperations>>,
) -> std::io::Result<DaemonHealthWorker> {
    let stop = Arc::new(AtomicBool::new(false));
    let worker_stop = Arc::clone(&stop);
    let thread = thread::Builder::new()
        .name("blueroute-capability-health".to_owned())
        .spawn(move || {
            // Starts from the startup result and follows every later check.
            let mut host_ok = startup_reconciled;
            while !worker_stop.load(Ordering::Acquire) {
                thread::park_timeout(HEALTH_RECHECK_INTERVAL);
                if worker_stop.load(Ordering::Acquire) {
                    break;
                }
                // A service restart can change capability observations. Keep
                // this expensive D-Bus probing entirely off the API executor.
                let reported = future::block_on(probe.report());
                if worker_stop.load(Ordering::Acquire) {
                    break;
                }
                if let Some(host) = &host {
                    host_ok = check_host(host.as_ref(), &service, host_ok);
                }
                let (health, capabilities, system) = match reported {
                    Ok(report) => (
                        health_for_support(Some(report.support), host_ok),
                        report.runtime.node.clone(),
                        Some(system_diagnostics_from_report(&report)),
                    ),
                    Err(_) => (HealthLevel::Degraded, NodeCapabilities::default(), None),
                };
                match service.update_runtime_observation(health, capabilities, system) {
                    Ok(true) => eprintln!(
                        "{}",
                        serde_json::json!({
                            "component": "daemon_runtime",
                            "event": "runtime_observation_updated",
                            "health": format!("{health:?}"),
                        })
                    ),
                    Ok(false) => {}
                    Err(_) => {
                        eprintln!("BlueRoute capability monitor could not update daemon health");
                        break;
                    }
                }
            }
        })?;
    Ok(DaemonHealthWorker {
        stop,
        thread: Some(thread),
    })
}

/// One running check of the host: repair what drifted (BR-03, C-01) and report whether it is
/// serving. An incomplete host, such as a NAP without its advertisement, is not ok, so health
/// stays Degraded until a later check completes the repair.
pub(crate) fn check_host(
    host: &dyn NetworkOperations,
    service: &DaemonService,
    was_ok: bool,
) -> bool {
    let result = future::block_on(host.reconcile_running());
    log_host_check(&result, was_ok);
    // The tick may have finished a committed leave (C-02).
    service.sync_closure();
    result.is_ok()
}

/// Log only what changed: a repair, a new failure, or recovery from one.
fn log_host_check(result: &Result<bool, CoreError>, was_ok: bool) {
    let event = match result {
        Ok(true) => Some(("host_runtime_repaired", "succeeded", None)),
        Ok(false) if !was_ok => Some(("host_runtime_recovered", "succeeded", None)),
        Err(error) if was_ok => Some(("host_runtime_check", "failed", Some(error.kind()))),
        _ => None,
    };
    if let Some((event, outcome, kind)) = event {
        eprintln!(
            "{}",
            serde_json::json!({
                "component": "daemon_runtime",
                "event": event,
                "outcome": outcome,
                "failure_class": kind.map(|kind| format!("{kind:?}")),
            })
        );
    }
}

fn health_for_support(
    support: Option<SystemSupportLevel>,
    startup_reconciled: bool,
) -> HealthLevel {
    match support {
        Some(SystemSupportLevel::Unsupported) => HealthLevel::Error,
        Some(SystemSupportLevel::Degraded) | None => HealthLevel::Degraded,
        Some(SystemSupportLevel::ClientOnly | SystemSupportLevel::FullySupported) => {
            if startup_reconciled {
                HealthLevel::Healthy
            } else {
                HealthLevel::Degraded
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host whose running checks return a scripted sequence, standing in for the repair passes
    /// of `reassert_bluetooth` (covered against a BlueZ stand-in in `single_star`).
    struct ScriptedHost {
        results: std::sync::Mutex<std::collections::VecDeque<Result<bool, CoreError>>>,
    }

    impl NetworkOperations for ScriptedHost {
        fn create_network(
            &self,
            _name: blueroute_core::DisplayName,
        ) -> crate::NetworkOperationFuture<'_, blueroute_core::NetworkId> {
            Box::pin(async {
                Err(CoreError::new(
                    blueroute_core::ErrorKind::Internal,
                    "unused",
                ))
            })
        }

        fn leave_network(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async {
                Err(CoreError::new(
                    blueroute_core::ErrorKind::Internal,
                    "unused",
                ))
            })
        }

        fn reconcile_running(&self) -> crate::NetworkOperationFuture<'_, bool> {
            let next = self.results.lock().unwrap().pop_front().unwrap();
            Box::pin(async move { next })
        }

        fn list_networks(
            &self,
        ) -> crate::NetworkOperationFuture<'_, Vec<blueroute_protocol::NetworkSummary>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn start_discovery(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }

        fn stop_discovery(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }
    }

    /// C-01-05 (ADV-03): while the advertisement is rejected the host is incomplete and status
    /// reads Degraded on every check. The first check that completes the repair restores Healthy
    /// in the same daemon, and an unchanged sample after it keeps Healthy.
    #[test]
    fn an_incomplete_host_reads_degraded_until_a_running_check_repairs_it() {
        let rejected = || {
            Err(CoreError::new(
                blueroute_core::ErrorKind::BluezUnavailable,
                "advertisement registration rejected",
            ))
        };
        let host = ScriptedHost {
            results: std::sync::Mutex::new(
                [rejected(), rejected(), Ok(true), Ok(false)]
                    .into_iter()
                    .collect(),
            ),
        };
        let service = DaemonService::new(
            NodeId::from_bytes([7; 16]),
            HealthLevel::Healthy,
            NodeCapabilities::default(),
        );
        let mut host_ok = true;
        for expected in [
            HealthLevel::Degraded,
            HealthLevel::Degraded,
            HealthLevel::Healthy,
            HealthLevel::Healthy,
        ] {
            host_ok = check_host(&host, &service, host_ok);
            let health = health_for_support(Some(SystemSupportLevel::FullySupported), host_ok);
            service
                .update_runtime_observation(health, NodeCapabilities::default(), None)
                .unwrap();
            assert_eq!(service.status_snapshot().unwrap().health, expected);
            assert_eq!(service.diagnostics_snapshot().unwrap().health, expected);
        }
        assert!(host.results.lock().unwrap().is_empty());
    }

    /// Notices in bursts: each count arrives together, then the source waits for the next.
    struct Bursts {
        bursts: std::collections::VecDeque<usize>,
        pending: usize,
        drained: usize,
    }

    impl HostChangeSource for Bursts {
        fn next_change(&mut self) -> Result<(), CoreError> {
            match self.bursts.pop_front() {
                Some(count) => {
                    self.pending = count - 1;
                    Ok(())
                }
                None => Err(CoreError::new(
                    blueroute_core::ErrorKind::Internal,
                    "a change notice subscription ended",
                )),
            }
        }

        fn drain(&mut self) -> Result<(), CoreError> {
            self.drained += self.pending;
            self.pending = 0;
            Ok(())
        }
    }

    #[test]
    fn each_burst_of_change_notices_asks_for_one_host_check_until_the_subscription_ends() {
        let mut source = Bursts {
            bursts: [5, 1, 3].into(),
            pending: 0,
            drained: 0,
        };
        let wakes = std::cell::Cell::new(0);
        let error = watch_host_changes(&mut source, &|| wakes.set(wakes.get() + 1), Duration::ZERO);
        assert_eq!(wakes.get(), 3, "one check per burst");
        assert_eq!(source.drained, 4 + 2, "the rest of each burst is dropped");
        assert_eq!(error.message(), "a change notice subscription ended");
    }
    use blueroute_core::{CapabilitySource, NodeId, Sourced};
    use blueroute_protocol::DiagnosticAdapter;

    #[test]
    fn live_service_loss_and_return_update_shared_status_and_diagnostics() {
        let service = DaemonService::new(
            NodeId::from_bytes([7; 16]),
            HealthLevel::Healthy,
            NodeCapabilities::default(),
        );
        let client_handle = service.clone();
        for (support, expected) in [
            (None, HealthLevel::Degraded),
            (Some(SystemSupportLevel::Unsupported), HealthLevel::Error),
            (Some(SystemSupportLevel::Degraded), HealthLevel::Degraded),
            (
                Some(SystemSupportLevel::FullySupported),
                HealthLevel::Healthy,
            ),
            (Some(SystemSupportLevel::ClientOnly), HealthLevel::Healthy),
        ] {
            assert_eq!(health_for_support(support, true), expected);
            assert!(service.update_runtime_health(expected).is_ok());
            assert_eq!(client_handle.status_snapshot().unwrap().health, expected);
            assert_eq!(
                client_handle.diagnostics_snapshot().unwrap().health,
                expected
            );
        }
    }

    #[test]
    fn failed_startup_reconciliation_cannot_report_healthy_on_service_return() {
        for support in [
            SystemSupportLevel::FullySupported,
            SystemSupportLevel::ClientOnly,
        ] {
            assert_eq!(
                health_for_support(Some(support), false),
                HealthLevel::Degraded
            );
        }
        assert_eq!(
            health_for_support(Some(SystemSupportLevel::Unsupported), false),
            HealthLevel::Error
        );
    }

    fn observed_adapter(name: &str, powered: bool) -> SystemDiagnosticMetadata {
        SystemDiagnosticMetadata {
            daemon_version: "0.1.0".into(),
            platform: "Linux".into(),
            kernel_release: Some("test-kernel".into()),
            bluez_version: Some("test-bluez".into()),
            network_backend_version: Some("test-networkmanager".into()),
            adapters: vec![DiagnosticAdapter {
                id: name.into(),
                powered,
                address: None,
                driver: None,
            }],
        }
    }

    #[test]
    fn live_adapter_inventory_and_capabilities_replace_stale_startup_data() {
        let service = DaemonService::new(
            NodeId::from_bytes([7; 16]),
            HealthLevel::Healthy,
            NodeCapabilities::default(),
        );
        let cloned_api = service.clone();
        let initial = observed_adapter("hci0", true);
        let ready = NodeCapabilities {
            adapter_usable: Some(Sourced::new(true, CapabilitySource::Discovered)),
            ..NodeCapabilities::default()
        };
        assert!(
            service
                .update_runtime_observation(
                    HealthLevel::Healthy,
                    ready.clone(),
                    Some(initial.clone())
                )
                .unwrap()
        );
        assert!(
            !service
                .update_runtime_observation(HealthLevel::Healthy, ready, Some(initial))
                .unwrap()
        );

        // Simulate a lost BlueZ adapter and unavailable NetworkManager.
        let lost = NodeCapabilities {
            adapter_usable: Some(Sourced::new(false, CapabilitySource::Discovered)),
            ..NodeCapabilities::default()
        };
        let mut missing = observed_adapter("hci0", false);
        missing.network_backend_version = None;
        assert!(
            service
                .update_runtime_observation(
                    HealthLevel::Degraded,
                    lost.clone(),
                    Some(missing.clone())
                )
                .unwrap()
        );
        assert_eq!(cloned_api.status_snapshot().unwrap().capabilities, lost);
        let degraded = cloned_api.diagnostics_snapshot().unwrap();
        assert_eq!(degraded.health, HealthLevel::Degraded);
        assert_eq!(degraded.system, Some(missing));
        assert!(degraded.observed_peers.is_none());
        assert!(degraded.topology.is_none());

        // An entirely failed probe must not preserve a stale available adapter.
        assert!(
            service
                .update_runtime_observation(
                    HealthLevel::Degraded,
                    NodeCapabilities::default(),
                    None,
                )
                .unwrap()
        );
        let unknown = cloned_api.diagnostics_snapshot().unwrap();
        assert_eq!(unknown.capabilities, NodeCapabilities::default());
        assert!(unknown.system.is_none());

        // A fresh controller observation replaces the old metadata on return.
        let replacement = observed_adapter("hci1", true);
        let recovered = NodeCapabilities {
            adapter_usable: Some(Sourced::new(true, CapabilitySource::Discovered)),
            ..NodeCapabilities::default()
        };
        assert!(
            service
                .update_runtime_observation(
                    HealthLevel::Healthy,
                    recovered.clone(),
                    Some(replacement.clone()),
                )
                .unwrap()
        );
        let status = cloned_api.status_snapshot().unwrap();
        assert_eq!(status.health, HealthLevel::Healthy);
        assert_eq!(status.capabilities, recovered);
        assert_eq!(
            cloned_api.diagnostics_snapshot().unwrap().system,
            Some(replacement)
        );
    }

    #[test]
    fn repeated_identical_sample_does_not_emit_another_transition() {
        let service = DaemonService::new(
            NodeId::from_bytes([7; 16]),
            HealthLevel::Healthy,
            NodeCapabilities::default(),
        );
        assert!(!service.update_runtime_health(HealthLevel::Healthy).unwrap());
        assert!(
            service
                .update_runtime_health(HealthLevel::Degraded)
                .unwrap()
        );
        assert!(
            !service
                .update_runtime_health(HealthLevel::Degraded)
                .unwrap()
        );
    }
}
