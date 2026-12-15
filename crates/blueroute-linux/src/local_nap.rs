//! A node's own PAN links by radio address, for the P9-004 topology actuator (T6d2b).
//!
//! [`RadioLinks`] is what the daemon's actuator backend needs from the radio: the kernel's BNEP
//! sessions and the ports of this node's bridge (to observe links), a PANU connect and
//! disconnect (to move between hubs), and the RIG-02 client release. [`LinuxRadioLinks`]
//! implements it over BlueZ and the kernel BNEP control socket, touching only sessions on this
//! network's own bridge or this node's own PANU links.
//!
//! Hardware note: a PANU session is told apart from an accepted NAP session by its role
//! (anything but [`BNEP_ROLE_NAP`]), as `bnep.rs` already assumes; that is not yet confirmed on
//! hardware for a node that is both a hub and a client.

use blueroute_core::{CoreError, ErrorKind};

use crate::{
    BluezBackend, BnepControl, BnepSession, BridgedClient, KernelBnep, NetworkInterfaceHandle,
    PanBackend, end_client_sessions,
};

/// This node's links, addressed by Bluetooth address.
pub trait RadioLinks: Send + Sync {
    /// Every BNEP session the kernel holds.
    fn sessions(&self) -> Result<Vec<BnepSession>, CoreError>;
    /// The interfaces enslaved to this network's bridge.
    fn bridge_ports(&self) -> Result<Vec<String>, CoreError>;
    /// Connect to the hub at `hub` as its PAN client.
    fn connect_panu(&self, hub: [u8; 6]) -> Result<(), CoreError>;
    /// Leave the hub at `hub`.
    fn disconnect_panu(&self, hub: [u8; 6]) -> Result<(), CoreError>;
    /// End the link of the client at `client`, which must be bridged into this network.
    fn release_client(&self, client: [u8; 6]) -> Result<(), CoreError>;
}

/// [`RadioLinks`] over BlueZ and the kernel, for one adapter and one bridge.
pub struct LinuxRadioLinks {
    bluez: BluezBackend,
    bnep: Box<dyn BnepControl>,
    adapter: String,
    bridge: NetworkInterfaceHandle,
}

impl LinuxRadioLinks {
    /// `adapter` is the controller name, such as `hci0`; `bridge` is this network's bridge.
    pub fn new(
        bluez: BluezBackend,
        adapter: impl Into<String>,
        bridge: NetworkInterfaceHandle,
    ) -> Result<Self, CoreError> {
        let adapter = adapter.into();
        let valid = adapter.len() > 3
            && adapter.len() <= 8
            && adapter.starts_with("hci")
            && adapter[3..].bytes().all(|byte| byte.is_ascii_digit());
        if !valid {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "the Bluetooth adapter name is not a controller name",
            ));
        }
        Ok(Self {
            bluez,
            bnep: Box::new(KernelBnep),
            adapter,
            bridge,
        })
    }

    /// Read and end BNEP sessions through `bnep` instead of the kernel. Tests use it to give
    /// the real links a stand-in kernel (P9-004 T6d3e); production uses the kernel.
    pub fn with_bnep_control(mut self, bnep: Box<dyn BnepControl>) -> Self {
        self.bnep = bnep;
        self
    }

    fn device(&self, peer: [u8; 6]) -> BridgedClient {
        BridgedClient {
            adapter: self.adapter.clone(),
            peer,
        }
    }
}

impl RadioLinks for LinuxRadioLinks {
    fn sessions(&self) -> Result<Vec<BnepSession>, CoreError> {
        self.bnep.sessions()
    }

    fn bridge_ports(&self) -> Result<Vec<String>, CoreError> {
        self.bnep.bridge_ports(&self.bridge)
    }

    fn connect_panu(&self, hub: [u8; 6]) -> Result<(), CoreError> {
        let peer = self.device(hub).device()?;
        futures_lite::future::block_on(self.bluez.connect_panu(peer)).map(|_| ())
    }

    fn disconnect_panu(&self, hub: [u8; 6]) -> Result<(), CoreError> {
        let peer = self.device(hub).device()?;
        futures_lite::future::block_on(self.bluez.disconnect_panu(peer))
    }

    fn release_client(&self, client: [u8; 6]) -> Result<(), CoreError> {
        let target = self.device(client);
        let bridged = crate::bridged_clients(self.bnep.as_ref(), &self.bridge)?;
        if !bridged.contains(&target) {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "the client to release is not bridged into this network",
            ));
        }
        // RIG-02 order: BlueZ drops the device first, then the kernel session ends.
        futures_lite::future::block_on(async {
            self.bluez.disconnect_device(&target.device()?).await?;
            end_client_sessions(self.bnep.as_ref(), &[target]).await
        })
    }
}
