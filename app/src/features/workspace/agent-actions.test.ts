import { expect, test } from "nsh/test";
import type { AgentStatus } from "../../generated";
import { agentActionFlags, isTerminalAgentStatus } from "./agent-actions";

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

test("resume enabled only when paused", () => {
  expect(agentActionFlags({ type: "paused" }).canResume).toBe(true);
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
