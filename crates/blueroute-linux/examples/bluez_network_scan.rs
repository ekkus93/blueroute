//! Scan for BlueRoute network advertisements and print the advertised network IDs (C-01 rig
//! check). Read-only apart from a bounded discovery window: no pairing, no adapter changes.
//! Advertised IDs are unauthenticated discovery metadata.

use std::error::Error;
use std::io;
use std::thread;
use std::time::Duration;

use blueroute_linux::{BluetoothBackend, BluezBackend};
use futures_lite::future;

const DISCOVERY_WINDOW: Duration = Duration::from_secs(15);

fn main() -> Result<(), Box<dyn Error>> {
    future::block_on(async {
        let backend = BluezBackend::connect_system().await?;
        let adapter = backend
            .adapters()
            .await?
            .into_iter()
            .find(|adapter| adapter.powered)
            .ok_or_else(|| io::Error::other("no powered Bluetooth adapter is available"))?;

        println!("adapter: {}", adapter.handle.as_str());
        println!("discovering for {} seconds...", DISCOVERY_WINDOW.as_secs());
        backend.start_discovery(adapter.handle.clone()).await?;
        thread::sleep(DISCOVERY_WINDOW);
        let networks = backend.discovered_network_ids(adapter.handle.clone()).await;
        let stop_result = backend.stop_discovery(adapter.handle).await;
        let networks = networks?;
        stop_result?;

        println!("advertised BlueRoute networks: {}", networks.len());
        for network in networks {
            println!("{network}");
        }
        Ok::<(), Box<dyn Error>>(())
    })
}
