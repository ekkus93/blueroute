//! Rig tool: list the kernel's BNEP sessions, or end the NAP sessions bridged into one bridge.
//!
//! `bnep_sessions` lists; `bnep_sessions --disconnect-bridge <bridge>` (root) disconnects.
use std::error::Error;

use blueroute_linux::{
    BnepControl, KernelBnep, NetworkInterfaceHandle, disconnect_bridged_clients,
};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, bridge] = args.as_slice()
        && flag == "--disconnect-bridge"
    {
        let bridge = NetworkInterfaceHandle::new(bridge.as_str())?;
        let ended =
            futures_lite::future::block_on(disconnect_bridged_clients(&KernelBnep, &bridge))?;
        for client in &ended {
            println!("ended the session of {}", client.device()?.as_str());
        }
        println!(
            "ended {} session(s) bridged into {}",
            ended.len(),
            bridge.as_str()
        );
        return Ok(());
    }
    for session in KernelBnep.sessions()? {
        let peer: Vec<String> = session
            .peer
            .iter()
            .map(|byte| format!("{byte:02X}"))
            .collect();
        println!(
            "interface={} peer={} role=0x{:04x}",
            session.interface,
            peer.join(":"),
            session.role
        );
    }
    Ok(())
}
