import { expect, test } from "nsh/test";
import type { AgentStatus } from "../../generated";
import { limitResumeHint, mapAgentStatus } from "./agent-status";
import { formatLimitClock } from "./limit-copy";

const RESET = Date.UTC(2026, 0, 1, 15, 0);

const ALL_STATUSES: readonly AgentStatus[] = [
  { type: "created" },
  { type: "starting" },
  { type: "idle" },
  { type: "running" },
  { type: "waiting_permission" },
  { type: "waiting_limit", provider: "claude" },
  { type: "waiting_limit", provider: "claude", resets_at: RESET },
  { type: "pausing" },
  { type: "paused" },
  { type: "asleep" },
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
    "Asleep",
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

test("mapAgentStatus waiting_limit hint matches sidebar copy", () => {
  expect(mapAgentStatus({ type: "waiting_limit", provider: "claude" }).hint).toBe(
    "waiting for limit",
  );
  expect(
    mapAgentStatus({
      type: "waiting_limit",
      provider: "claude",
      resets_at: RESET,
    }).hint,
  ).toBe(`waiting for limit until ${formatLimitClock(RESET)}`);
});

test("limitResumeHint returns HH:MM for the sidebar time slot", () => {
  expect(limitResumeHint({ type: "running" })).toBe(null);
  expect(limitResumeHint({ type: "waiting_limit", provider: "claude" })).toBe(
    null,
  );
  expect(
    limitResumeHint({
      type: "waiting_limit",
      provider: "claude",
      resets_at: RESET,
    }),
  ).toBe(formatLimitClock(RESET));
});

test("asleep has a hollow dot and a queued agent shows its slot position", () => {
  const asleep = mapAgentStatus({ type: "asleep" });
  expect(asleep.kind).toBe("asleep");
  expect(asleep.dotClass).toContain("border-s-idle");
  const queued = mapAgentStatus({ type: "created" }, 2);
  expect([queued.kind, queued.label, queued.hint]).toEqual([
    "queued",
    "Queued",
    "waiting for a slot (#2)",
  ]);
  expect(mapAgentStatus({ type: "idle" }, 1).label).toBe("Idle");
});
