import { expect, test } from "nsh/test";
import type { CommandRun, ProviderSetupStatus } from "../../generated";
import type { DeviceEntry, LinkState } from "../devices/model";
import { footerHints } from "./footer-hints";

function device(id: string, state: LinkState, local = false): DeviceEntry {
  return {
    id,
    name: id,
    local,
    state,
    path: null,
    rttMs: null,
    offlineSince: null,
    lastSeen: null,
    daemonVersion: null,
    updateAvailable: false,
  };
}

const run = (type: "running" | "queued"): CommandRun =>
  ({
    status: type === "running" ? { type } : { type, position: 1, reason: { type: "heavy_cap" } },
  }) as unknown as CommandRun;

const ready = { provider: "claude", state: "ready", found: [] } as unknown as ProviderSetupStatus;

test("only this device: no devices hint; nothing running: no commands hint", () => {
  const hints = footerHints({ devices: [device("local", "online", true)], runs: [], providers: [] });
  expect(hints).toEqual({ devices: null, commands: null, providers: null });
});

test("remote devices show online of total; commands show running and queued", () => {
  const hints = footerHints({
    devices: [device("local", "online", true), device("vps", "online"), device("home", "offline")],
    runs: [run("running"), run("running"), run("queued")],
    providers: [ready],
  });
  expect(hints).toEqual({ devices: "2/3", commands: "2 · 1 queued", providers: "1 ready" });
});

test("running commands without a queue show the count alone", () => {
  const hints = footerHints({ devices: [], runs: [run("running")], providers: [] });
  expect(hints.commands).toBe("1");
});
