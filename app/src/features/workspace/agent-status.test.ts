import { expect, test } from "nsh/test";
import type { AgentStatus } from "../../generated";
import { limitResumeHint, mapAgentStatus } from "./agent-status";

const ALL_STATUSES: readonly AgentStatus[] = [
  { type: "created" },
  { type: "starting" },
  { type: "idle" },
  { type: "running" },
  { type: "waiting_permission" },
  { type: "waiting_limit", provider: "claude" },
  { type: "waiting_limit", provider: "claude", resets_at: Date.UTC(2026, 0, 1, 15, 0) },
  { type: "pausing" },
  { type: "paused" },
  { type: "stopped" },
  { type: "failed", reason: "boom" },
];

test("mapAgentStatus covers every AgentStatus variant", () => {
  const labels = ALL_STATUSES.map((status) => mapAgentStatus(status).label);
  expect(labels).toEqual([
    "Created",
    "Starting",
    "Idle",
    "Running",
    "Permission",
    "Limit",
    "Limit",
    "Pausing",
    "Paused",
    "Stopped",
    "Failed",
  ]);
});

test("mapAgentStatus uses design colours for key statuses", () => {
  expect(mapAgentStatus({ type: "running" }).dotClass).toBe("bg-s-run");
  expect(mapAgentStatus({ type: "waiting_permission" }).dotClass).toBe("bg-s-perm");
  expect(mapAgentStatus({ type: "waiting_limit", provider: "x" }).dotClass).toBe(
    "bg-s-wait",
  );
  expect(mapAgentStatus({ type: "paused" }).dotClass).toBe("bg-s-pause");
  expect(mapAgentStatus({ type: "stopped" }).dotClass).toBe("bg-s-idle");
  expect(mapAgentStatus({ type: "failed", reason: "x" }).dotClass).toBe("bg-s-fail");
});

test("mapAgentStatus waiting_limit hint uses reset time when present", () => {
  const view = mapAgentStatus({
    type: "waiting_limit",
    provider: "claude",
    resets_at: Date.UTC(2026, 0, 1, 15, 0),
  });
  expect(view.hint).toMatch(/^\d{2}:\d{2}$/);
});

test("limitResumeHint returns time only when waiting_limit has resets_at", () => {
  expect(limitResumeHint({ type: "running" })).toBe(null);
  expect(limitResumeHint({ type: "waiting_limit", provider: "claude" })).toBe(
    null,
  );
  const withReset = limitResumeHint({
    type: "waiting_limit",
    provider: "claude",
    resets_at: Date.UTC(2026, 0, 1, 15, 0),
  });
  expect(withReset).toMatch(/^\d{2}:\d{2}$/);
});
