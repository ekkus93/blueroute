// Typed, read-only access to daemon snapshots. These are the only Tauri commands the
// frontend may call; they mirror `apps/desktop/src-tauri/build.rs` and the capability file.
import { invoke } from "@tauri-apps/api/core";

export type HealthLevel = "healthy" | "degraded" | "reconnecting" | "error";
export type ActionAvailability = "prerequisites_observed" | "blocked" | "unknown";
export type PlatformIssue =
  | "adapter_missing_or_disabled"
  | "adapter_unverified"
  | "pan_client_unsupported"
  | "pan_host_unsupported"
  | "pan_client_unverified"
  | "pan_host_unverified"
  | "network_backend_unsupported"
  | "network_backend_unverified"
  | "daemon_degraded"
  | "daemon_health_unknown"
  | "production_join_unavailable";
export type Reachability = "local" | "direct_link" | "same_pan_segment" | "routed" | "unreachable";
export type DesktopError =
  | "daemon_unavailable"
  | "permission_denied"
  | "unsupported"
  | "operational"
  | "unexpected_response"
  | "invalid_name"
  | "address_conflict"
  | "peer_authentication"
  | "leave_cleanup_pending"
  | "export_failed"
  | "authorization_dismissed"
  | "no_password_prompt"
  | "session_not_allowed";

export interface PlatformCheck {
  summary: string;
  issues: PlatformIssue[];
  create: ActionAvailability;
  join: ActionAvailability;
  join_enabled: boolean;
  internet_sharing_enabled: boolean;
}

export interface DesktopOverview {
  local_node: string | null;
  network: string | null;
  health: HealthLevel;
  adapter_available: boolean | null;
  can_host: boolean | null;
  can_join: boolean | null;
  authenticated_remote_peers: number | null;
  internet_sharing_available: boolean;
  /** A policy setting, never a measured Bluetooth limit. */
  client_limit: { value: number; source: LimitSource } | null;
  /** This computer's public key fingerprint, for comparing by hand when another computer
   * enrolls it. Display only; it authorizes nothing. */
  local_key_fingerprint: string | null;
}

export type LimitSource = "discovered" | "measured" | "configured" | "conservative_default";

export interface NetworkSummary {
  id: string;
  name: string;
  member_count: number;
}

/** The `needs_attention` reason of a joined client whose host closed the network (P7-006);
 * the same text as `blueroute_protocol::HOST_CLOSED_NETWORK_REASON`. */
export const HOST_CLOSED_NETWORK_REASON = "the host closed this network";

/** A joined client's link to its host; `null` when this computer is not a joined client. */
export type ClientLinkState =
  | { type: "connecting"; data: { attempt: number } }
  | { type: "waiting"; data: { attempt: number; retry_in_seconds: number } }
  | { type: "established" }
  | { type: "needs_attention"; data: { reason: string } }
  | { type: "gave_up"; data: { attempts: number } };

export interface NodeSummary {
  id: string;
  name: string;
  reachability: Reachability;
  /** What another computer said about itself over its authenticated connection (API 1.9).
   * Its own claims, for display only. Absent for this computer. */
  reported?: ReportedFacts | null;
}

export interface ReportedFacts {
  software_version: string;
  capabilities: ReportedCapabilities;
}

/** The capabilities the app shows; the daemon sends more, which are ignored here. */
export interface ReportedCapabilities {
  adapter_usable?: { value: boolean; source: LimitSource } | null;
  panu?: { value: boolean; source: LimitSource } | null;
  nap?: { value: boolean; source: LimitSource } | null;
}

export const daemon = {
  platformCheck: () => invoke<PlatformCheck>("platform_check"),
  overview: () => invoke<DesktopOverview>("overview"),
  networks: () => invoke<NetworkSummary[]>("networks"),
  devices: () => invoke<NodeSummary[]>("devices"),
  clientLink: () => invoke<ClientLinkState | null>("client_link"),
  /** Mutation. The daemon authorizes it through PolicyKit. */
  createNetwork: (name: string) => invoke<void>("create_network", { name }),
  /** Mutation with no arguments. The daemon authorizes it through PolicyKit. */
  leaveNetwork: () => invoke<void>("leave_network"),
  /** Mutation with no arguments. The daemon authorizes it through PolicyKit. */
  retryClientReconnect: () => invoke<void>("retry_client_reconnect"),
  /** Mutation. Renames this computer (a label only). The daemon authorizes it through PolicyKit. */
  setDeviceName: (name: string) => invoke<void>("set_device_name", { name }),
  /**
   * Reads only, then writes one new, private, redacted support bundle into the Downloads folder
   * (or the home folder). Takes no arguments: the app chooses the name. Returns the file's path.
   */
  exportSupportBundle: () => invoke<string>("export_support_bundle"),
} as const;
