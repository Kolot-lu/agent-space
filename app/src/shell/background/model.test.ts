import { expect, test } from "nsh/test";
import type { DaemonRunInfo } from "../../api";
import { agentCountLabel, backgroundLabel, planQuit, ranWithoutApp } from "./model";

const APP: DaemonRunInfo = { startedBy: "app", startedAtMs: 1_000 };
const MANUAL: DaemonRunInfo = { startedBy: "manual", startedAtMs: 1_000 };
const SERVICE: DaemonRunInfo = { startedBy: "service", startedAtMs: 1_000 };

test("quit leaves a daemon the app did not start alone", () => {
  for (const run of [MANUAL, SERVICE, null, { startedBy: null, startedAtMs: null }]) {
    expect(planQuit({ run, connected: true, working: 3, choice: "stop" })).toBe("quit");
  }
  expect(planQuit({ run: APP, connected: false, working: 0, choice: "ask" })).toBe("quit");
});

test("an idle app-started daemon stops with the app", () => {
  for (const choice of ["ask", "keep", "stop"] as const) {
    expect(planQuit({ run: APP, connected: true, working: 0, choice })).toBe("stop");
  }
});

test("working agents follow the stored choice", () => {
  expect(planQuit({ run: APP, connected: true, working: 2, choice: "ask" })).toBe("ask");
  expect(planQuit({ run: APP, connected: true, working: 2, choice: "keep" })).toBe("keep");
  expect(planQuit({ run: APP, connected: true, working: 2, choice: "stop" })).toBe(
    "stop_agents",
  );
});

test("a daemon counts as background only when it started well before the app", () => {
  const appStart = 100_000;
  expect(ranWithoutApp({ startedBy: "app", startedAtMs: appStart - 60_000 }, appStart)).toBe(
    true,
  );
  expect(ranWithoutApp({ startedBy: "app", startedAtMs: appStart + 2_000 }, appStart)).toBe(
    false,
  );
  expect(ranWithoutApp({ startedBy: "app", startedAtMs: appStart - 1_000 }, appStart)).toBe(
    false,
  );
  expect(ranWithoutApp({ startedBy: null, startedAtMs: null }, appStart)).toBe(false);
  expect(ranWithoutApp(null, appStart)).toBe(false);
});

test("background label names the start time and the agents", () => {
  const at = new Date(2026, 0, 2, 14, 2).getTime();
  expect(backgroundLabel(at, 2)).toBe("Running in background since 14:02 · 2 agents");
  expect(backgroundLabel(at, 1)).toBe("Running in background since 14:02 · 1 agent");
  expect(backgroundLabel(at, 0)).toBe("Running in background since 14:02");
  expect(agentCountLabel(5)).toBe("5 agents");
});
