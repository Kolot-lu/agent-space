import type {
  DevicePermission,
  DeviceRecord,
  DeviceStatus,
  Transport,
} from "../../../generated";
import type { StatusKind } from "../../../ui";
import {
  isEndpointId,
  isHttpsUrl,
  normalizePairCode,
  parsePairLink,
} from "../../../api";

export type DeviceStatusView = {
  readonly kind: StatusKind;
  readonly label: string;
  /** Extra line under the chips (error, hint); null when there is none. */
  readonly detail: string | null;
  /** Round trip, only while online. */
  readonly latency: string | null;
};

/** Short clock text for "offline since". */
export function formatSince(ms: number, nowMs: number): string {
  const minutes = Math.max(0, Math.round((nowMs - ms) / 60_000));
  if (minutes < 1) {
    return "just now";
  }
  if (minutes < 60) {
    return `${minutes} min ago`;
  }
  const hours = Math.round(minutes / 60);
  return hours < 48 ? `${hours} h ago` : `${Math.round(hours / 24)} d ago`;
}

/** Status dot/pill text, latency and error for one device. */
export function statusView(
  status: DeviceStatus | undefined,
  lastSeen: number | undefined,
  nowMs: number,
): DeviceStatusView {
  switch (status?.state) {
    case "online":
      return { kind: "done", label: "Online", detail: null, latency: `${status.rtt_ms} ms` };
    case "offline":
      return {
        kind: "idle",
        label: `Offline · ${formatSince(status.since, nowMs)}`,
        detail: status.error,
        latency: null,
      };
    case "incompatible":
      return {
        kind: "waiting",
        label: "Incompatible",
        detail:
          status.daemon_version != null
            ? `The daemon runs ${status.daemon_version}, which this app cannot talk to. Update one of them.`
            : "The daemon version does not match this app. Update one of them.",
        latency: null,
      };
    case "unauthorized":
      return {
        kind: "failed",
        label: "Unauthorized",
        detail: "Access revoked or key changed. Pair again to reconnect.",
        latency: null,
      };
    default:
      return {
        kind: "running",
        label: "Connecting",
        detail: lastSeen != null ? `Last seen ${formatSince(lastSeen, nowMs)}` : null,
        latency: null,
      };
  }
}

/** Connection label from the live path, else from the stored transport. */
export function connectionLabel(device: DeviceRecord, status: DeviceStatus | undefined): string {
  if (status?.state === "online") {
    return { ssh: "SSH", direct: "VPN", iroh_direct: "P2P direct", iroh_relayed: "P2P relay" }[
      status.path
    ];
  }
  return { ssh: "SSH", direct: "VPN", iroh: "P2P" }[device.transport.kind];
}

export function permissionLabel(permission: DevicePermission): string {
  return permission === "full" ? "Full control" : "View only";
}

/** One-line address of a transport for the card and the change form. */
export function transportSummary(transport: Transport): string {
  switch (transport.kind) {
    case "ssh":
      return transport.port != null ? `${transport.target}:${transport.port}` : transport.target;
    case "direct":
      return transport.url;
    case "iroh":
      return `${transport.endpoint_id.slice(0, 12)}…`;
  }
}

/** Form values shared by Add device (step 2) and Change connection. */
export type ConnectMethod = "p2p" | "ssh" | "vpn";

export type TransportDraft = {
  method: ConnectMethod;
  link: string;
  endpointId: string;
  relay: string;
  code: string;
  sshTarget: string;
  sshPort: string;
  sshIdentity: string;
  sshRemotePort: string;
  url: string;
};

export function emptyDraft(method: ConnectMethod = "p2p"): TransportDraft {
  return {
    method,
    link: "",
    endpointId: "",
    relay: "",
    code: "",
    sshTarget: "",
    sshPort: "",
    sshIdentity: "",
    sshRemotePort: "7420",
    url: "",
  };
}

/** Draft for editing an existing transport (no code). */
export function draftFromTransport(transport: Transport): TransportDraft {
  const base = emptyDraft(
    transport.kind === "ssh" ? "ssh" : transport.kind === "direct" ? "vpn" : "p2p",
  );
  switch (transport.kind) {
    case "ssh":
      return {
        ...base,
        sshTarget: transport.target,
        sshPort: transport.port != null ? String(transport.port) : "",
        sshIdentity: transport.identity_file ?? "",
        sshRemotePort: String(transport.remote_port),
      };
    case "direct":
      return { ...base, url: transport.url };
    case "iroh":
      return { ...base, endpointId: transport.endpoint_id, relay: transport.relay ?? "" };
  }
}

export type DraftResult =
  | {
      readonly ok: true;
      readonly transport: Transport;
      /** Normalised `XXXXX-XXXXX`; empty when the draft carries no code. */
      readonly code: string;
      /** Empty when the draft suggests none: the device then takes its daemon's name. */
      readonly name: string;
    }
  | { readonly ok: false; readonly error: string };

const bad = (error: string): DraftResult => ({ ok: false, error });

function port(text: string, label: string): number | string | undefined {
  if (text.trim() === "") {
    return undefined;
  }
  const value = Number(text);
  return Number.isInteger(value) && value > 0 && value < 65_536
    ? value
    : `${label} must be a number from 1 to 65535.`;
}

function hostOf(text: string): string {
  const stripped = text.replace(/^[a-z]+:\/\//i, "").replace(/^[^@]*@/, "");
  return stripped.split(/[/:?#]/)[0] ?? "";
}

/** Validates a draft and builds the transport; `needCode` is false for Change connection. */
export function buildFromDraft(draft: TransportDraft, needCode: boolean): DraftResult {
  const pasted = draft.link.trim();
  let codeText = draft.code;
  let endpoint = draft.endpointId.trim();
  let relay = draft.relay.trim();
  if (draft.method === "p2p" && pasted !== "") {
    const parsed = parsePairLink(pasted);
    if (!parsed.ok) {
      return bad(parsed.error);
    }
    codeText = parsed.link.code;
    endpoint = parsed.link.endpointId ?? endpoint;
    relay = parsed.link.relay ?? relay;
  }
  const code = codeText.trim() === "" ? "" : (normalizePairCode(codeText) ?? null);
  if (code == null || (needCode && code === "")) {
    return bad("Enter the 10-character pairing code (XXXXX-XXXXX).");
  }
  const withCode = (transport: Transport, name: string): DraftResult => ({
    ok: true,
    transport,
    code,
    name,
  });
  if (draft.method === "ssh") {
    return buildSsh(draft, withCode);
  }
  if (draft.method === "vpn") {
    const url = draft.url.trim();
    return /^wss?:\/\/[^\s/]+/i.test(url)
      ? withCode({ kind: "direct", url }, hostOf(url))
      : bad("Enter a ws:// or wss:// address, for example wss://10.0.0.2:7420.");
  }
  if (!isEndpointId(endpoint)) {
    return bad("Enter the device's endpoint id, or paste the kas://pair link.");
  }
  if (relay !== "" && !isHttpsUrl(relay)) {
    return bad("The relay must be an https:// URL.");
  }
  return withCode(
    { kind: "iroh", endpoint_id: endpoint, ...(relay !== "" ? { relay } : {}) },
    "",
  );
}

function buildSsh(
  draft: TransportDraft,
  done: (transport: Transport, name: string) => DraftResult,
): DraftResult {
  const target = draft.sshTarget.trim();
  if (!/^[^\s@]+@[^\s@]+$|^[^\s@]+$/.test(target) || target === "") {
    return bad("Enter the SSH target as user@host.");
  }
  const sshPort = port(draft.sshPort, "The SSH port");
  const remote = port(draft.sshRemotePort, "The remote port");
  if (typeof sshPort === "string") {
    return bad(sshPort);
  }
  if (typeof remote === "string") {
    return bad(remote);
  }
  const identity = draft.sshIdentity.trim();
  return done(
    {
      kind: "ssh",
      target,
      ...(sshPort != null ? { port: sshPort } : {}),
      ...(identity !== "" ? { identity_file: identity } : {}),
      remote_port: remote ?? 7420,
    },
    hostOf(target),
  );
}

/** `m:ss` countdown to an expiry; "expired" once reached. */
export function formatCountdown(expiresAt: number, nowMs: number): string {
  const seconds = Math.ceil((expiresAt - nowMs) / 1000);
  if (seconds <= 0) {
    return "expired";
  }
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}
