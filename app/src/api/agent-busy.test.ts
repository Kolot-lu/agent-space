import { expect, test } from "nsh/test";
import { isBusyAgentStatus } from "./agent-busy";

test("isBusyAgentStatus matches the daemon busy set", () => {
  expect(isBusyAgentStatus({ type: "starting" })).toBe(true);
  expect(isBusyAgentStatus({ type: "running" })).toBe(true);
  expect(isBusyAgentStatus({ type: "waiting_permission" })).toBe(true);
  expect(isBusyAgentStatus({ type: "waiting_limit", provider: "claude" })).toBe(
    true,
  );
  expect(isBusyAgentStatus({ type: "pausing" })).toBe(true);
  expect(isBusyAgentStatus({ type: "idle" })).toBe(false);
  expect(isBusyAgentStatus({ type: "paused" })).toBe(false);
  expect(isBusyAgentStatus({ type: "stopped" })).toBe(false);
  expect(isBusyAgentStatus({ type: "created" })).toBe(false);
  expect(isBusyAgentStatus({ type: "failed", reason: "x" })).toBe(false);
});
