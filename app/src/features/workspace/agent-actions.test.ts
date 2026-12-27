import { expect, test } from "nsh/test";
import type { AgentStatus } from "../../generated";
import { agentActionFlags, agentSessionAction, isTerminalAgentStatus } from "./agent-actions";

test("pause enabled only for running and waiting statuses", () => {
  const pausable: AgentStatus[] = [
    { type: "running" },
    { type: "waiting_permission" },
    { type: "waiting_limit", provider: "claude" },
  ];
  for (const status of pausable) {
    expect(agentActionFlags(status).canPause).toBe(true);
  }
  expect(agentActionFlags({ type: "idle" }).canPause).toBe(false);
  expect(agentActionFlags({ type: "paused" }).canPause).toBe(false);
  expect(agentActionFlags({ type: "stopped" }).canPause).toBe(false);
});

test("resume enabled for paused, stopped and failed agents", () => {
  expect(agentActionFlags({ type: "paused" }).canResume).toBe(true);
  expect(agentActionFlags({ type: "stopped" }).canResume).toBe(true);
  expect(agentActionFlags({ type: "failed", reason: "x" }).canResume).toBe(true);
  expect(agentActionFlags({ type: "running" }).canResume).toBe(false);
  expect(agentActionFlags({ type: "pausing" }).canResume).toBe(false);
});

test("stop disabled for terminal statuses", () => {
  expect(agentActionFlags({ type: "running" }).canStop).toBe(true);
  expect(agentActionFlags({ type: "stopped" }).canStop).toBe(false);
  expect(agentActionFlags({ type: "failed", reason: "x" }).canStop).toBe(false);
});

test("isTerminalAgentStatus matches stopped and failed", () => {
  expect(isTerminalAgentStatus({ type: "stopped" })).toBe(true);
  expect(isTerminalAgentStatus({ type: "failed", reason: "x" })).toBe(true);
  expect(isTerminalAgentStatus({ type: "running" })).toBe(false);
});

test("send disabled for created and terminal statuses", () => {
  expect(agentActionFlags({ type: "idle" }).canSend).toBe(true);
  expect(agentActionFlags({ type: "created" }).canSend).toBe(false);
  expect(agentActionFlags({ type: "stopped" }).canSend).toBe(false);
});

test("session action: start now when queued, wake when asleep, sleep when idle", () => {
  const command = (status: AgentStatus, queued = false, limitAsleep = false) =>
    agentSessionAction(status, queued, limitAsleep)?.command ?? null;
  expect(command({ type: "created" }, true)).toBe("start_queued_now");
  expect(command({ type: "asleep" }, true)).toBe("start_queued_now");
  expect(command({ type: "asleep" })).toBe("wake_agent");
  expect(command({ type: "idle" })).toBe("sleep_agent");
  expect(command({ type: "waiting_limit", provider: "claude" })).toBe("sleep_agent");
  expect(command({ type: "waiting_limit", provider: "claude" }, false, true)).toBe(null);
  expect(command({ type: "running" })).toBe(null);
  expect(command({ type: "created" })).toBe(null);
  expect(agentActionFlags({ type: "asleep" }).canSend).toBe(true);
});
