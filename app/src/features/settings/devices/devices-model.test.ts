import { expect, test } from "nsh/test";
import {
  buildFromDraft,
  connectionLabel,
  emptyDraft,
  formatCountdown,
  statusView,
} from "./devices-model";
import { DEVICE_VPS } from "./devices-fixtures";

const NOW = 1_700_000_600_000;
const ENDPOINT = "k7q2m9x4t8w1z5c3v6b0n2d4f6g8h1jk";

test("status views cover every state", () => {
  expect(statusView({ state: "online", path: "ssh", rtt_ms: 38 }, undefined, NOW).latency).toBe("38 ms");
  const off = statusView({ state: "offline", since: NOW - 7_200_000, error: "connection refused" }, undefined, NOW);
  expect(off.label).toBe("Offline · 2 h ago");
  expect(off.detail).toBe("connection refused");
  expect(statusView({ state: "incompatible", daemon_version: "0.1.0" }, undefined, NOW).detail).toContain("0.1.0");
  expect(statusView({ state: "unauthorized" }, undefined, NOW).detail).toContain("Pair again");
  expect(statusView({ state: "connecting" }, undefined, NOW).label).toBe("Connecting");
  expect(statusView(undefined, undefined, NOW).kind).toBe("running");
});

test("connection label follows the live path, else the stored transport", () => {
  expect(connectionLabel(DEVICE_VPS, { state: "online", path: "iroh_relayed", rtt_ms: 90 })).toBe("P2P relay");
  expect(connectionLabel(DEVICE_VPS, { state: "online", path: "iroh_direct", rtt_ms: 9 })).toBe("P2P direct");
  expect(connectionLabel(DEVICE_VPS, { state: "offline", since: 1, error: "x" })).toBe("SSH");
});

test("P2P draft needs an endpoint id and a valid code", () => {
  const draft = { ...emptyDraft("p2p"), endpointId: ENDPOINT, code: "abcde12345" };
  const result = buildFromDraft(draft, true);
  expect(result.ok).toBe(true);
  if (result.ok) {
    expect(result.code).toBe("ABCDE-12345");
    expect(result.transport).toEqual({ kind: "iroh", endpoint_id: ENDPOINT });
  }
  expect(buildFromDraft({ ...draft, code: "short" }, true).ok).toBe(false);
  expect(buildFromDraft({ ...draft, endpointId: "x" }, true).ok).toBe(false);
  expect(buildFromDraft({ ...draft, relay: "http://r.example.invalid" }, true).ok).toBe(false);
});

test("a pasted link fills code, endpoint and relay", () => {
  const link = `kas://pair?code=ABCDE-12345&iroh=${ENDPOINT}&relay=https%3A%2F%2Frelay.example.invalid`;
  const result = buildFromDraft({ ...emptyDraft("p2p"), link }, true);
  expect(result.ok).toBe(true);
  if (result.ok) {
    expect(result.transport).toEqual({ kind: "iroh", endpoint_id: ENDPOINT, relay: "https://relay.example.invalid" });
    // No name suggested: the sidecar takes the one the daemon reports.
    expect(result.name).toBe("");
  }
  expect(buildFromDraft({ ...emptyDraft("p2p"), link: "kas://pair?fp=A" }, true).ok).toBe(false);
});

test("SSH draft builds a transport with defaults and validates ports", () => {
  const draft = { ...emptyDraft("ssh"), sshTarget: "deploy@vps.example.invalid", code: "ABCDE-12345" };
  const result = buildFromDraft(draft, true);
  expect(result.ok && result.transport).toEqual({
    kind: "ssh",
    target: "deploy@vps.example.invalid",
    remote_port: 7420,
  });
  expect(result.ok && result.name).toBe("vps.example.invalid");
  expect(buildFromDraft({ ...draft, sshPort: "99999" }, true).ok).toBe(false);
  expect(buildFromDraft({ ...draft, sshTarget: "" }, true).ok).toBe(false);
});

test("VPN draft needs a ws or wss address; change-connection needs no code", () => {
  const draft = { ...emptyDraft("vpn"), url: "ws://10.0.0.2:7420" };
  expect(buildFromDraft(draft, false).ok).toBe(true);
  expect(buildFromDraft(draft, true).ok).toBe(false);
  expect(buildFromDraft({ ...draft, url: "http://10.0.0.2" }, false).ok).toBe(false);
});

test("countdown formats minutes and seconds", () => {
  expect(formatCountdown(NOW + 581_000, NOW)).toBe("9:41");
  expect(formatCountdown(NOW - 1, NOW)).toBe("expired");
});
