import type { ConnectPath, DeviceStatus } from "../../generated";

/** Registry key of this machine's own daemon. */
export const LOCAL_DEVICE = "this-device";

/** Filter value that shows every device. */
export const ALL_DEVICES = "all";

export type LinkState = "online" | "connecting" | "offline" | "incompatible" | "unauthorized";

/** One device as the shell sees it. */
export type DeviceEntry = {
  readonly id: string;
  readonly name: string;
  readonly local: boolean;
  readonly state: LinkState;
  readonly path: ConnectPath | null;
  readonly rttMs: number | null;
  /** When the link went down (offline only). */
  readonly offlineSince: number | null;
  readonly lastSeen: number | null;
  readonly daemonVersion: string | null;
  /** The remote daemon runs another version than this laptop's. */
  readonly updateAvailable: boolean;
};

export function linkState(status: DeviceStatus | undefined): LinkState {
  return status?.state ?? "connecting";
}

/** Short status text for the switcher ("direct · 38 ms", "offline · 2h"). */
export function statusText(entry: DeviceEntry, nowMs: number): string {
  if (entry.local) {
    return "local";
  }
  switch (entry.state) {
    case "online":
      return `${pathLabel(entry.path)}${entry.rttMs == null ? "" : ` · ${entry.rttMs} ms`}`;
    case "offline":
      return `offline · ${ago(nowMs - (entry.lastSeen ?? entry.offlineSince ?? nowMs))}`;
    case "connecting":
      return "connecting";
    case "incompatible":
      return "incompatible";
    case "unauthorized":
      return "unauthorized";
  }
}

function pathLabel(path: ConnectPath | null): string {
  switch (path) {
    case "iroh_direct":
      return "direct P2P";
    case "iroh_relayed":
      return "relay";
    case "ssh":
      return "SSH";
    case "direct":
    default:
      return "direct";
  }
}

/** Compact age: "now", "5m", "2h", "3d". */
export function ago(deltaMs: number): string {
  const minutes = Math.floor(Math.max(0, deltaMs) / 60_000);
  if (minutes < 1) {
    return "now";
  }
  if (minutes < 60) {
    return `${minutes}m`;
  }
  const hours = Math.floor(minutes / 60);
  return hours < 48 ? `${hours}h` : `${Math.floor(hours / 24)}d`;
}

/** "2 online · 1 offline" summary under "All devices". */
export function summaryText(entries: readonly DeviceEntry[]): string {
  const online = entries.filter((e) => e.state === "online").length;
  const offline = entries.filter((e) => e.state === "offline").length;
  return offline === 0 ? `${online} online` : `${online} online · ${offline} offline`;
}

export function versionDiffers(local: string | null, remote: string | null): boolean {
  return local != null && remote != null && local !== remote;
}
