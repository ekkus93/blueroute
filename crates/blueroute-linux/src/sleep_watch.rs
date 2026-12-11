//! System sleep notices from systemd-logind (P13-005), so the daemon can check its links as soon
//! as the computer wakes instead of at its next timer. Read-only: BlueRoute takes no sleep
//! inhibitor lock and never delays a suspend.
use blueroute_core::{CoreError, ErrorKind};
use futures_lite::StreamExt;
use zbus::message::Type as MessageType;
use zbus::{Connection, MatchRule, Message, MessageStream};

const LOGIND_SERVICE: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_MANAGER: &str = "org.freedesktop.login1.Manager";
const PREPARE_FOR_SLEEP: &str = "PrepareForSleep";

fn sleep_watch_error(message: &'static str, error: impl std::fmt::Display) -> CoreError {
    CoreError::with_diagnostic(ErrorKind::Internal, message, error.to_string())
}

/// A subscription to logind's `PrepareForSleep` signal on the system bus.
pub struct SleepWatch {
    stream: MessageStream,
}

impl SleepWatch {
    pub async fn connect_system() -> Result<Self, CoreError> {
        let connection = Connection::system()
            .await
            .map_err(|error| sleep_watch_error("failed to connect to the system bus", error))?;
        Self::connect(&connection).await
    }

    pub async fn connect(connection: &Connection) -> Result<Self, CoreError> {
        let rule = MatchRule::builder()
            .msg_type(MessageType::Signal)
            .sender(LOGIND_SERVICE)
            .and_then(|rule| rule.path(LOGIND_PATH))
            .and_then(|rule| rule.interface(LOGIND_MANAGER))
            .and_then(|rule| rule.member(PREPARE_FOR_SLEEP))
            .map_err(|error| sleep_watch_error("failed to build the sleep subscription", error))?
            .build();
        let stream = MessageStream::for_match_rule(rule, connection, Some(16))
            .await
            .map_err(|error| sleep_watch_error("failed to subscribe to sleep notices", error))?;
        Ok(Self { stream })
    }

    /// Wait for the computer to wake from sleep. An error means the subscription ended.
    pub async fn next_resume(&mut self) -> Result<(), CoreError> {
        while let Some(message) = self.stream.next().await {
            let message = message
                .map_err(|error| sleep_watch_error("failed to read a sleep notice", error))?;
            if is_resume(&message) {
                return Ok(());
            }
        }
        Err(CoreError::new(
            ErrorKind::Internal,
            "the sleep notice subscription ended",
        ))
    }
}

/// `PrepareForSleep(false)` is sent after resume; `true` before suspend.
fn is_resume(message: &Message) -> bool {
    let header = message.header();
    header.interface().map(|name| name.as_str()) == Some(LOGIND_MANAGER)
        && header.member().map(|name| name.as_str()) == Some(PREPARE_FOR_SLEEP)
        && message.body().deserialize::<bool>() == Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(interface: &str, member: &str, going_to_sleep: bool) -> Message {
        Message::signal(LOGIND_PATH, interface, member)
            .unwrap()
            .build(&(going_to_sleep,))
            .unwrap()
    }

    #[test]
    fn only_prepare_for_sleep_false_is_a_resume() {
        assert!(is_resume(&signal(LOGIND_MANAGER, PREPARE_FOR_SLEEP, false)));
        assert!(!is_resume(&signal(LOGIND_MANAGER, PREPARE_FOR_SLEEP, true)));
        assert!(!is_resume(&signal(
            LOGIND_MANAGER,
            "PrepareForShutdown",
            false
        )));
        assert!(!is_resume(&signal(
            "org.example.Other",
            PREPARE_FOR_SLEEP,
            false
        )));
        let wrong_body = Message::signal(LOGIND_PATH, LOGIND_MANAGER, PREPARE_FOR_SLEEP)
            .unwrap()
            .build(&("no",))
            .unwrap();
        assert!(!is_resume(&wrong_body));
    }
}
