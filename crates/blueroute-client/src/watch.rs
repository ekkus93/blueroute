//! The one daemon watcher behind the desktop and TUI live views (CR-F2, WATCH-1..WATCH-4).
//!
//! Event payloads never leave this module: a front end only learns that the link came up, that
//! something changed, or that the link is lost, and then rereads its typed snapshots. Losing the
//! owner ends the subscription even when the daemon never emits an Event (see
//! [`crate::EventSubscription::next_event`]); the watcher then reports the loss and reconnects
//! with bounded exponential backoff to a freshly validated, owner-bound subscription. An
//! incompatible owner never connects, so it stays unavailable. A [`ServiceAppearance`] cuts a
//! backoff wait short when the service's name gets an owner, so a restarted service is picked up
//! at once instead of after up to 30 s.
use std::future::Future;
use std::ops::ControlFlow;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_io::Timer;
use blueroute_protocol::DBUS_SERVICE_NAME;
use futures_lite::{StreamExt, future};
use zbus::Connection;
use zbus::fdo::{DBusProxy, NameOwnerChangedStream};

use crate::{BlueRouteClient, ClientError};

const INITIAL_DELAY: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(30);

/// A payload-free change in the daemon link.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WatchSignal {
    /// A version-checked, owner-bound event subscription is established; reread snapshots.
    Connected,
    /// The daemon reported a change (a `StateChanged` invalidation or a typed event); reread
    /// snapshots. Whatever it carried is dropped.
    Changed,
    /// The link is lost or unavailable; anything shown from before is no longer current.
    Disconnected,
}

/// Delay before reconnect attempt `attempt` (0-based): 1 s, 2 s, 4 s … capped at 30 s.
pub fn reconnect_delay(attempt: u32) -> Duration {
    INITIAL_DELAY
        .saturating_mul(2u32.saturating_pow(attempt.min(16)))
        .min(MAX_DELAY)
}

/// Watch the daemon until `notify` returns [`ControlFlow::Break`], then release the subscription
/// and return.
///
/// `connect` builds a fresh client for each attempt and `sleep` waits out a backoff delay; both
/// are injected so tests can use a private bus and a fast clock while production keeps the
/// [`reconnect_delay`] schedule. `Disconnected` is reported once per loss, not once per failed
/// attempt; the attempt count restarts after every successful connection.
pub async fn watch<Connect, Connecting, Sleep, Sleeping>(
    mut connect: Connect,
    mut sleep: Sleep,
    mut notify: impl FnMut(WatchSignal) -> ControlFlow<()>,
) where
    Connect: FnMut() -> Connecting,
    Connecting: Future<Output = Result<BlueRouteClient, ClientError>>,
    Sleep: FnMut(Duration) -> Sleeping,
    Sleeping: Future<Output = ()>,
{
    let mut attempt: u32 = 0;
    let mut reported_loss = false;
    loop {
        if let Ok(client) = connect().await
            && let Ok(mut changes) = client.changes().await
        {
            attempt = 0;
            reported_loss = false;
            if notify(WatchSignal::Connected).is_break() {
                return;
            }
            while changes.next_change().await.is_ok() {
                if notify(WatchSignal::Changed).is_break() {
                    return;
                }
            }
        }
        if !reported_loss {
            reported_loss = true;
            if notify(WatchSignal::Disconnected).is_break() {
                return;
            }
        }
        sleep(reconnect_delay(attempt)).await;
        attempt = attempt.saturating_add(1);
    }
}

/// Ends a reconnect backoff wait early when BlueRoute's well-known name gets an owner: the
/// service started or restarted. Only a hint to try now: the attempt that follows still checks
/// the owner and its API version, so a notice can never connect anything by itself. Best effort:
/// without a subscription every wait runs its full delay.
#[derive(Clone, Default)]
pub struct ServiceAppearance(Arc<Mutex<Option<NameOwnerChangedStream>>>);

impl ServiceAppearance {
    /// Subscribe on a system-bus connection of its own. Subscribe before the first attempt, so
    /// a service that appears just after a failed attempt is not missed.
    pub async fn subscribe_system() -> Self {
        match Connection::system().await {
            Ok(connection) => Self::subscribe(&connection).await,
            Err(_) => Self::default(),
        }
    }

    /// Subscribe on `connection`, which should be used for nothing else: notices queue there
    /// while the watcher is connected.
    pub async fn subscribe(connection: &Connection) -> Self {
        let stream = match DBusProxy::new(connection).await {
            Ok(proxy) => proxy
                .receive_name_owner_changed_with_args(&[(0, DBUS_SERVICE_NAME)])
                .await
                .ok(),
            Err(_) => None,
        };
        Self(Arc::new(Mutex::new(stream)))
    }

    /// Wait `delay`, or less if the name gets an owner meanwhile (or got one since the last
    /// wait), but never less than the first backoff step (1 s), so a service that drops and
    /// retakes its name many times in a row is not chased through every cycle. Use it as
    /// [`watch`]'s backoff sleep.
    pub fn sleep(&self, delay: Duration) -> impl Future<Output = ()> + Send + use<> {
        let slot = self.0.clone();
        async move {
            let earliest = std::time::Instant::now() + delay.min(INITIAL_DELAY);
            let taken = slot.lock().ok().and_then(|mut stream| stream.take());
            let Some(mut stream) = taken else {
                Timer::after(delay).await;
                return;
            };
            let mut ended = false;
            future::or(
                async {
                    Timer::after(delay).await;
                },
                async {
                    while let Some(change) = stream.next().await {
                        if change.args().is_ok_and(|args| args.new_owner().is_some()) {
                            Timer::at(earliest).await;
                            return;
                        }
                    }
                    // The subscription ended: wait out the delay, and use timers alone from now on.
                    ended = true;
                    future::pending::<()>().await;
                },
            )
            .await;
            if !ended && let Ok(mut slot) = slot.lock() {
                *slot = Some(stream);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconnect_backoff_is_exponential_and_bounded() {
        assert_eq!(reconnect_delay(0), Duration::from_secs(1));
        assert_eq!(reconnect_delay(1), Duration::from_secs(2));
        assert_eq!(reconnect_delay(3), Duration::from_secs(8));
        assert_eq!(reconnect_delay(4), Duration::from_secs(16));
        assert_eq!(reconnect_delay(5), Duration::from_secs(30));
        assert_eq!(reconnect_delay(u32::MAX), Duration::from_secs(30));
    }
}
