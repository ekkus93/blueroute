//! P13-005: `SleepWatch` against a stand-in for systemd-logind on a private bus. The stand-in
//! owns logind's name and sends the real `PrepareForSleep` signal; a sender that does not own
//! the name is ignored. Run with `dbus-run-session -- cargo test -p blueroute-linux --test
//! sleep_watch -- --ignored`.
use std::time::Duration;

use blueroute_linux::SleepWatch;
use futures_lite::future;
use zbus::Connection;

const PATH: &str = "/org/freedesktop/login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";

async fn prepare_for_sleep(connection: &Connection, going_to_sleep: bool) {
    connection
        .emit_signal(
            None::<&str>,
            PATH,
            MANAGER,
            "PrepareForSleep",
            &(going_to_sleep,),
        )
        .await
        .unwrap();
}

#[test]
#[ignore = "needs a private session bus (dbus-run-session)"]
fn a_resume_from_logind_is_reported_and_other_notices_are_not() {
    async_io::block_on(async {
        let watcher = Connection::session().await.unwrap();
        let logind = Connection::session().await.unwrap();
        logind.request_name("org.freedesktop.login1").await.unwrap();
        let impostor = Connection::session().await.unwrap();
        let mut watch = SleepWatch::connect(&watcher).await.unwrap();

        // Going to sleep, and a "resume" from a sender that is not logind: not a resume.
        prepare_for_sleep(&logind, true).await;
        prepare_for_sleep(&impostor, false).await;
        let early = future::or(async { Some(watch.next_resume().await) }, async {
            async_io::Timer::after(Duration::from_millis(300)).await;
            None
        })
        .await;
        assert!(early.is_none(), "only logind's resume counts");

        prepare_for_sleep(&logind, false).await;
        let woke = future::or(async { Some(watch.next_resume().await) }, async {
            async_io::Timer::after(Duration::from_secs(5)).await;
            None
        })
        .await;
        assert!(matches!(woke, Some(Ok(()))), "{woke:?}");
    });
}
