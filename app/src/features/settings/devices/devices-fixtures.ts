import type {
  DeviceRecord,
  DeviceStatus,
  PairedClientDto,
  PairingCodeDto,
  RemoteAuditDto,
} from "../../../generated";

/** Fixed clock for tests and screenshots. */
export const NOW = 1_700_000_600_000;
const MIN = 60_000;

export const DEVICE_VPS: DeviceRecord = {
  id: "dev-build",
  name: "build-server",
  daemon_key: "YnVpbGQtc2VydmVyLWtleS1ieXRlcy0wMDAwMDAwMDA=",
  transport: { kind: "ssh", target: "deploy@vps.example.invalid", remote_port: 7420 },
  permission: "full",
  added_at: NOW - 90 * 24 * 60 * MIN,
  last_seen: NOW - MIN,
};

export const DEVICE_HOME: DeviceRecord = {
  id: "dev-home",
  name: "home-pc",
  daemon_key: "aG9tZS1wYy1rZXktYnl0ZXMtMDAwMDAwMDAwMDAwMDA=",
  transport: { kind: "iroh", endpoint_id: "k7q2m9x4t8w1z5c3v6b0n2d4f6g8h1jk" },
  permission: "view_only",
  added_at: NOW - 40 * 24 * 60 * MIN,
  last_seen: NOW - 120 * MIN,
};

export const DEVICE_LAB: DeviceRecord = {
  id: "dev-lab",
  name: "lab-box",
  daemon_key: "bGFiLWJveC1rZXktYnl0ZXMtMDAwMDAwMDAwMDAwMDA=",
  transport: { kind: "direct", url: "ws://10.0.0.2:7420" },
  permission: "full",
  added_at: NOW - 5 * 24 * 60 * MIN,
};

export const DEVICE_OLD: DeviceRecord = {
  id: "dev-old",
  name: "old-laptop",
  daemon_key: "b2xkLWxhcHRvcC1rZXktYnl0ZXMtMDAwMDAwMDAwMDA=",
  transport: { kind: "ssh", target: "me@10.0.0.9", port: 2222, remote_port: 7420 },
  permission: "full",
  added_at: NOW - 200 * 24 * 60 * MIN,
};

export const DEVICES: readonly DeviceRecord[] = [DEVICE_VPS, DEVICE_HOME, DEVICE_LAB, DEVICE_OLD];

export const STATUSES: Readonly<Record<string, DeviceStatus>> = {
  "dev-build": { state: "online", path: "ssh", rtt_ms: 38 },
  "dev-home": { state: "offline", since: NOW - 120 * MIN, error: "connection timed out" },
  "dev-lab": { state: "unauthorized" },
  "dev-old": { state: "incompatible", daemon_version: "0.0.9" },
};

export const PAIRING_CODE: PairingCodeDto = {
  code: "7K3QD-8M2XA",
  expires_at: NOW + 9 * MIN + 41_000,
  permission: "full",
  daemon_key: "dGhpcy1kZXZpY2Uta2V5LWJ5dGVzLTAwMDAwMDAwMDA=",
  daemon_name: "this-mac",
  fingerprint: "AB12-CD34-EF56-GH78",
  link: "kas://pair?code=7K3QD-8M2XA&fp=AB12-CD34-EF56-GH78",
};

export const PAIRED_CLIENTS: readonly PairedClientDto[] = [
  {
    key: "cGhvbmUta2V5LWJ5dGVzLTAwMDAwMDAwMDAwMDAwMDA=",
    name: "work-laptop",
    permission: "full",
    created_at: NOW - 30 * 24 * 60 * MIN,
    last_seen: NOW - 3 * MIN,
  },
  {
    key: "dGFibGV0LWtleS1ieXRlcy0wMDAwMDAwMDAwMDAwMDA=",
    name: "review-tablet",
    permission: "view_only",
    created_at: NOW - 6 * 24 * 60 * MIN,
  },
];

export const AUDIT: readonly RemoteAuditDto[] = [
  { client_key: "a", client_name: "work-laptop", command: "StartAgent", at: NOW - 4 * MIN, outcome: "ok" },
  { client_key: "a", client_name: "work-laptop", command: "ApprovePermission", at: NOW - 9 * MIN, outcome: "ok" },
  { client_key: "b", client_name: "review-tablet", command: "StopAgent", at: NOW - 61 * MIN, outcome: "error" },
];
