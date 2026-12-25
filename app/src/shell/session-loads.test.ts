import { signal } from "nsh";
import { expect, test } from "nsh/test";
import type { DaemonClient } from "../api";
import { SAMPLE_DOCTOR_REPORT } from "../features/doctor";
import { createProviderSetupStore } from "../features/providers/store";
import type { Command, DoctorReport, ProviderInfo, ProviderSetupStatus } from "../generated";
import { loadDoctor } from "./session-loads";

const CATALOG = [
  { id: "claude", display_name: "Claude Code", supports_mcp: true, availability: "available" },
] as unknown as ProviderInfo[];

const STATUSES: ProviderSetupStatus[] = [{ provider: "claude", state: "ready", found: [] }];

/**
 * Daemon whose Doctor and provider statuses hang (and time out) while `blocked` is true, as
 * they did behind a keychain prompt; the provider catalog always answers.
 */
function blockingDaemon() {
  const daemon = { blocked: true };
  const client = {
    status: "open",
    subscribe: () => () => {},
    request: async (command: Command) => {
      if (command.type === "list_providers") {
        return { status: "success", output: { type: "providers", providers: CATALOG } };
      }
      if (daemon.blocked) {
        await new Promise((resolve) => setTimeout(resolve, 20));
        throw new Error("request timed out after 30000ms");
      }
      if (command.type === "doctor") {
        return { status: "success", output: { type: "doctor", report: SAMPLE_DOCTOR_REPORT } };
      }
      return { status: "success", output: { type: "provider_statuses", statuses: STATUSES } };
    },
  } as unknown as DaemonClient;
  return { daemon, client };
}

function doctorState() {
  return {
    report: signal<DoctorReport | null>(null),
    doctorError: signal<string | null>(null),
    doctorLoading: signal(true),
    providers: signal<ProviderInfo[] | null>(null),
  };
}

test("the provider catalog loads even while Doctor times out", async () => {
  const { client } = blockingDaemon();
  const state = doctorState();
  await loadDoctor(state, client);
  expect(state.providers()?.map((row) => row.id)).toEqual(["claude"]);
  expect(state.report()).toBeNull();
  expect(state.doctorError()).toContain("timed out");
  expect(state.doctorLoading()).toBe(false);
});

test("retry recovers once the daemon answers again", async () => {
  const { daemon, client } = blockingDaemon();
  const state = doctorState();
  const store = createProviderSetupStore();
  await Promise.all([loadDoctor(state, client), store.load(client)]);
  expect(store.error()).toContain("timed out");
  expect(store.statuses()).toBeNull();

  daemon.blocked = false;
  await Promise.all([loadDoctor(state, client), store.load(client)]);
  expect(store.error()).toBeNull();
  expect(store.statuses()).toEqual(STATUSES);
  expect(state.report()).toEqual(SAMPLE_DOCTOR_REPORT);
  expect(state.doctorError()).toBeNull();
  expect(state.providers()?.map((row) => row.id)).toEqual(["claude"]);
});
