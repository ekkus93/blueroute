//! Read-only rig probe: print the active IPv4 prefixes NetworkManager reports, with the
//! interface each is on, and the addresses on BlueRoute-owned profiles.

use std::error::Error;

use blueroute_linux::{IpNetworkBackend, IpNetworkObservationBackend, NetworkManagerBackend};
use futures_lite::future;

fn main() -> Result<(), Box<dyn Error>> {
    future::block_on(async {
        let backend = NetworkManagerBackend::connect_system().await?;
        for active in backend.active_ipv4_prefixes_with_interfaces().await? {
            println!(
                "active {:?} on {:?}",
                active.prefix,
                active
                    .interface
                    .as_ref()
                    .map(|interface| interface.as_str())
            );
        }
        for owned in backend.addresses().await? {
            println!(
                "owned {:?} on {} for {}",
                owned.prefix,
                owned.interface.as_str(),
                owned.owner
            );
        }
        Ok(())
    })
}
