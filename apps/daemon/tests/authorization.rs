use std::collections::HashMap;
use std::error::Error;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use blueroute_core::{DisplayName, HealthLevel, NetworkId, NodeCapabilities, NodeId};
use blueroute_daemon::{
    DaemonService, INTERNET_SHARING_ACTION_ID, JoinNetworkFuture, JoinNetworkOperations,
    MODIFY_ACTION_ID, NetworkOperationFuture, NetworkOperations, PeerTrustFuture,
    PeerTrustOperations,
};
use blueroute_protocol::{
    ApiVersion, Command, DBUS_INTERFACE_NAME, DBUS_OBJECT_PATH, DBUS_SERVICE_NAME, DaemonStatus,
    NetworkSummary, Response, decode_response, encode_command,
};
use futures_lite::future;
use zbus::connection::Builder;
use zbus::interface;
use zbus::zvariant::OwnedValue;
use zbus::{Connection, Proxy};

const POLICYKIT_SERVICE: &str = "org.freedesktop.PolicyKit1";
const POLICYKIT_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";

#[derive(Clone)]
struct MockAuthority {
    authorized: Arc<AtomicBool>,
    calls: Arc<AtomicUsize>,
    last_action: Arc<Mutex<Option<String>>>,
    last_subject_kind: Arc<Mutex<Option<String>>>,
    last_flags: Arc<Mutex<Option<u32>>>,
}

#[interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl MockAuthority {
    fn check_authorization(
        &self,
        subject: (String, HashMap<String, OwnedValue>),
        action_id: &str,
        _details: HashMap<String, String>,
        flags: u32,
        _cancellation_id: &str,
    ) -> (bool, bool, HashMap<String, String>) {
        self.calls.fetch_add(1, Ordering::SeqCst);
        *self.last_action.lock().unwrap() = Some(action_id.to_owned());
        *self.last_subject_kind.lock().unwrap() = Some(subject.0);
        *self.last_flags.lock().unwrap() = Some(flags);
        assert!(
            subject.1.contains_key("name"),
            "PolicyKit subject must identify the original D-Bus sender"
        );
        (
            self.authorized.load(Ordering::SeqCst),
            false,
            HashMap::new(),
        )
    }
}

#[derive(Clone)]
struct FakeNetworkOperations {
    created_network: NetworkId,
    create_calls: Arc<AtomicUsize>,
    leave_calls: Arc<AtomicUsize>,
    start_discovery_calls: Arc<AtomicUsize>,
    stop_discovery_calls: Arc<AtomicUsize>,
}

impl NetworkOperations for FakeNetworkOperations {
    fn create_network(&self, _name: DisplayName) -> NetworkOperationFuture<'_, NetworkId> {
        Box::pin(async move {
            self.create_calls.fetch_add(1, Ordering::SeqCst);
            Ok(self.created_network)
        })
    }

    fn leave_network(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            self.leave_calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }

    fn list_networks(&self) -> NetworkOperationFuture<'_, Vec<NetworkSummary>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn start_discovery(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            self.start_discovery_calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }

    fn stop_discovery(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            self.stop_discovery_calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }
}

#[derive(Clone, Default)]
struct FakeJoinNetworkOperations {
    calls: Arc<AtomicUsize>,
}

impl JoinNetworkOperations for FakeJoinNetworkOperations {
    fn join_network(&self, _network: NetworkId) -> JoinNetworkFuture<'_, ()> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }
}

#[derive(Clone, Default)]
struct FakePeerTrustOperations {
    trust_calls: Arc<AtomicUsize>,
    forget_calls: Arc<AtomicUsize>,
}

impl PeerTrustOperations for FakePeerTrustOperations {
    fn trust_peer(&self, _node: NodeId) -> PeerTrustFuture<'_, ()> {
        Box::pin(async move {
            self.trust_calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }

    fn forget_peer(&self, _node: NodeId) -> PeerTrustFuture<'_, ()> {
        Box::pin(async move {
            self.forget_calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }
}

const ACCESS_DENIED: &str = "org.freedesktop.DBus.Error.AccessDenied";

/// The D-Bus error name a client receives, however zbus surfaces it.
fn error_name(error: &zbus::Error) -> String {
    use zbus::DBusError;
    match error {
        zbus::Error::MethodError(name, _, _) => name.to_string(),
        zbus::Error::FDO(error) => error.name().to_string(),
        other => format!("unexpected non-D-Bus error: {other}"),
    }
}

#[test]
#[ignore = "requires an isolated D-Bus session; CI runs this under dbus-run-session"]
fn authorization_is_read_only_by_default_and_polkit_gates_mutations() -> Result<(), Box<dyn Error>>
{
    future::block_on(async {
        let authorized = Arc::new(AtomicBool::new(false));
        let calls = Arc::new(AtomicUsize::new(0));
        let last_action = Arc::new(Mutex::new(None));
        let last_subject_kind = Arc::new(Mutex::new(None));
        let last_flags = Arc::new(Mutex::new(None));
        let authority = Builder::session()?
            .name(POLICYKIT_SERVICE)?
            .serve_at(
                POLICYKIT_PATH,
                MockAuthority {
                    authorized: authorized.clone(),
                    calls: calls.clone(),
                    last_action: last_action.clone(),
                    last_subject_kind: last_subject_kind.clone(),
                    last_flags: last_flags.clone(),
                },
            )?
            .build()
            .await?;

        let created_network = NetworkId::from_bytes([8; 16]);
        let create_calls = Arc::new(AtomicUsize::new(0));
        let leave_calls = Arc::new(AtomicUsize::new(0));
        let start_discovery_calls = Arc::new(AtomicUsize::new(0));
        let stop_discovery_calls = Arc::new(AtomicUsize::new(0));
        let peer_trust = FakePeerTrustOperations::default();
        let trust_calls = peer_trust.trust_calls.clone();
        let forget_calls = peer_trust.forget_calls.clone();
        let join_network = FakeJoinNetworkOperations::default();
        let join_calls = join_network.calls.clone();
        let service = DaemonService::with_operations(
            DaemonStatus {
                api_version: ApiVersion::CURRENT,
                local_node: Some(NodeId::from_bytes([7; 16])),
                current_network: None,
                health: HealthLevel::Healthy,
                capabilities: NodeCapabilities::default(),
            },
            Arc::new(FakeNetworkOperations {
                created_network,
                create_calls: create_calls.clone(),
                leave_calls: leave_calls.clone(),
                start_discovery_calls: start_discovery_calls.clone(),
                stop_discovery_calls: stop_discovery_calls.clone(),
            }),
            Arc::new(peer_trust),
        )
        .with_join_network_operations(Arc::new(join_network));
        let _server = Builder::session()?
            .name(DBUS_SERVICE_NAME)?
            .serve_at(DBUS_OBJECT_PATH, service)?
            .build()
            .await?;
        let client = Connection::session().await?;
        let proxy = Proxy::new(
            &client,
            DBUS_SERVICE_NAME,
            DBUS_OBJECT_PATH,
            DBUS_INTERFACE_NAME,
        )
        .await?;

        let get_status = encode_command(&Command::GetStatus)?;
        let payload: String = proxy.call("Request", &(get_status.clone(),)).await?;
        assert!(matches!(decode_response(&payload)?, Response::Status(_)));
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "read-only requests must not contact PolicyKit"
        );

        let malformed: zbus::Result<String> = proxy.call("Request", &("{",)).await;
        assert_eq!(
            error_name(&malformed.expect_err("malformed requests must fail")),
            "org.freedesktop.DBus.Error.InvalidArgs"
        );
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "malformed requests must fail before authorization"
        );

        let create_network = encode_command(&Command::CreateNetwork {
            name: DisplayName::new("Authorization test").unwrap(),
        })?;
        let denied: zbus::Result<String> = proxy.call("Request", &(create_network.clone(),)).await;
        let denied = denied.expect_err("unauthorized mutation must fail closed");
        // The exact error name, not text: clients classify failures only by name.
        assert_eq!(error_name(&denied), ACCESS_DENIED);
        // API 1.10: the refusal code follows the message. This mock PolicyKit refuses without a
        // challenge or a dismissed prompt, which is a session that may not make changes.
        let zbus::Error::MethodError(_, Some(message), reply) = &denied else {
            panic!("a refusal must be a method error with a message: {denied:?}");
        };
        let (body_message, code): (String, String) = reply.body().deserialize()?;
        assert_eq!(&body_message, message);
        assert_eq!(code, "not_allowed");
        assert!(message.contains("remote desktop and SSH"), "{message}");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(create_calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            last_action.lock().unwrap().as_deref(),
            Some(MODIFY_ACTION_ID)
        );
        assert_eq!(
            last_subject_kind.lock().unwrap().as_deref(),
            Some("system-bus-name")
        );
        assert_eq!(*last_flags.lock().unwrap(), Some(1));

        let join_network_command = encode_command(&Command::JoinNetwork {
            network: created_network,
        })?;
        let denied: zbus::Result<String> = proxy
            .call("Request", &(join_network_command.clone(),))
            .await;
        assert!(
            error_name(&denied.expect_err("unauthorized join must fail closed")) == ACCESS_DENIED
        );
        assert_eq!(join_calls.load(Ordering::SeqCst), 0);

        let leave_network_command = encode_command(&Command::LeaveNetwork)?;
        let denied: zbus::Result<String> = proxy
            .call("Request", &(leave_network_command.clone(),))
            .await;
        assert!(
            error_name(&denied.expect_err("unauthorized leave must fail closed")) == ACCESS_DENIED
        );
        assert_eq!(leave_calls.load(Ordering::SeqCst), 0);

        let peer = NodeId::from_bytes([9; 16]);
        let trust_peer = encode_command(&Command::TrustPeer { node: peer })?;
        let denied: zbus::Result<String> = proxy.call("Request", &(trust_peer.clone(),)).await;
        assert!(
            error_name(&denied.expect_err("unauthorized peer approval must fail closed"))
                == ACCESS_DENIED
        );
        assert_eq!(trust_calls.load(Ordering::SeqCst), 0);

        authorized.store(true, Ordering::SeqCst);
        let payload: String = proxy.call("Request", &(create_network,)).await?;
        assert_eq!(decode_response(&payload)?, Response::Ack);
        assert_eq!(create_calls.load(Ordering::SeqCst), 1);
        assert_eq!(calls.load(Ordering::SeqCst), 5);

        let payload: String = proxy.call("Request", &(join_network_command,)).await?;
        assert_eq!(decode_response(&payload)?, Response::Ack);
        assert_eq!(join_calls.load(Ordering::SeqCst), 1);

        let payload: String = proxy.call("Request", &(trust_peer,)).await?;
        assert_eq!(decode_response(&payload)?, Response::Ack);
        assert_eq!(trust_calls.load(Ordering::SeqCst), 1);

        let forget_peer = encode_command(&Command::ForgetPeer { node: peer })?;
        let payload: String = proxy.call("Request", &(forget_peer,)).await?;
        assert_eq!(decode_response(&payload)?, Response::Ack);
        assert_eq!(forget_calls.load(Ordering::SeqCst), 1);

        let payload: String = proxy.call("Request", &(leave_network_command,)).await?;
        assert_eq!(decode_response(&payload)?, Response::Ack);
        assert_eq!(leave_calls.load(Ordering::SeqCst), 1);

        let payload: String = proxy.call("Request", &(get_status,)).await?;
        let Response::Status(status) = decode_response(&payload)? else {
            panic!("GetStatus must return a status response");
        };
        assert_eq!(status.current_network, None);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            9,
            "status inspection after join/trust mutations must remain read-only"
        );

        let start_discovery = encode_command(&Command::StartDiscovery)?;
        let payload: String = proxy.call("Request", &(start_discovery,)).await?;
        assert_eq!(decode_response(&payload)?, Response::Ack);
        assert_eq!(start_discovery_calls.load(Ordering::SeqCst), 1);

        let stop_discovery = encode_command(&Command::StopDiscovery)?;
        let payload: String = proxy.call("Request", &(stop_discovery,)).await?;
        assert_eq!(decode_response(&payload)?, Response::Ack);
        assert_eq!(stop_discovery_calls.load(Ordering::SeqCst), 1);

        let internet = encode_command(&Command::SetInternetSharing { enabled: true })?;
        let reserved: zbus::Result<String> = proxy.call("Request", &(internet,)).await;
        let error = reserved.expect_err("reserved gateway command remains unimplemented");
        assert!(error.to_string().contains("NotSupported"));
        assert_eq!(
            last_action.lock().unwrap().as_deref(),
            Some(INTERNET_SHARING_ACTION_ID)
        );

        assert!(authority.release_name(POLICYKIT_SERVICE).await?);
        authority.close().await?;
        authorized.store(false, Ordering::SeqCst);
        let unavailable = encode_command(&Command::StartDiscovery)?;
        let error: zbus::Result<String> = proxy.call("Request", &(unavailable,)).await;
        assert!(
            error_name(&error.expect_err("missing PolicyKit must fail closed")) == ACCESS_DENIED
        );
        assert_eq!(
            start_discovery_calls.load(Ordering::SeqCst),
            1,
            "authorization failure must prevent discovery dispatch"
        );

        Ok(())
    })
}
