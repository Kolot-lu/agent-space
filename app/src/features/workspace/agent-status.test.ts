import { expect, test } from "nsh/test";
import type { AgentStatus } from "../../generated";
import { statusToken } from "../../ui";
import { agentFacts, limitResumeHint, mapAgentStatus, type AgentFacts } from "./agent-status";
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
    "Needs you",
    "Limit",
    "Limit",
    "Pausing",
    "Paused",
    "Asleep",
    "Stopped",
    "Failed",
  ]);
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

test("every state has its own icon and colour", () => {
  const looks = [
    mapAgentStatus({ type: "running" }),
    mapAgentStatus({ type: "starting" }),
    mapAgentStatus({ type: "idle" }, null, { command: { position: null } }),
    mapAgentStatus({ type: "waiting_permission" }),
    mapAgentStatus({ type: "idle" }, null, { question: true }),
    mapAgentStatus({ type: "waiting_limit", provider: "claude" }),
    mapAgentStatus({ type: "idle" }),
    mapAgentStatus({ type: "asleep" }),
    mapAgentStatus({ type: "paused" }),
    mapAgentStatus({ type: "asleep" }, 2),
    mapAgentStatus({ type: "stopped" }),
    mapAgentStatus({ type: "failed", reason: "boom" }),
  ].map((view) => `${statusToken(view.kind).icon} ${statusToken(view.kind).colorToken}`);
  expect(looks).toEqual([
    "activity s-run",
    "clock s-run",
    "hourglass s-wait",
    "shield s-perm",
    "message s-perm",
    "clock s-wait",
    "circle s-done",
    "moon s-idle",
    "pause s-pause",
    "list s-queue",
    "square s-idle",
    "x-circle s-fail",
  ]);
});

test("when several states apply the more urgent one shows", () => {
  const all: AgentFacts = { permission: true, question: true, command: { position: 2 } };
  const kind = (facts: AgentFacts, type: "idle" | "running" | "asleep" = "idle") =>
    mapAgentStatus({ type }, 1, facts).kind;
  expect(mapAgentStatus({ type: "failed", reason: "x" }, 1, all).kind).toBe("failed");
  expect(kind(all, "running")).toBe("permission");
  expect(kind({ question: true, command: { position: 2 } }, "running")).toBe("question");
  expect(kind({ command: { position: 2 } }, "running")).toBe("running");
  expect(kind({ command: { position: 2 } }, "asleep")).toBe("command");
  expect(mapAgentStatus({ type: "waiting_limit", provider: "x" }, null, all).kind).toBe("permission");
  expect(kind({}, "asleep")).toBe("queued");
});

test("the hover says in words what the agent waits for", () => {
  expect(mapAgentStatus({ type: "asleep" }).tooltip).toBe("Asleep: wakes on your next message");
  expect(mapAgentStatus({ type: "idle" }, null, { command: { position: 2 } }).tooltip).toBe(
    "Waiting for its command, number 2 in the queue",
  );
  expect(mapAgentStatus({ type: "created" }, 2).tooltip).toBe("Queued for a session slot (#2)");
});

test("an agent's facts come from its own requests, questions and commands", () => {
  const question = { asker: "a", status: "escalated", waiting: ["b"] };
  const questions = [question] as unknown as Parameters<typeof agentFacts>[2];
  expect(agentFacts("a", [], questions, []).question).toBe(true);
  expect(agentFacts("b", [], questions, []).question).toBe(true);
  expect(agentFacts("c", [], questions, [])).toEqual({
    permission: false,
    question: false,
    command: null,
  });
});
