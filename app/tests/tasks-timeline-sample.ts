import type {
  TaskTimeline,
  TimelineEntry,
  TimelineLane,
  TimelineRef,
} from "../src/generated";
import {
  REVIEW_BACKEND,
  REVIEW_TASK_CHECKPOINTS,
  REVIEW_TASK_TODO,
} from "./tasks-review-sample";

const BACKEND = REVIEW_BACKEND.id;

function atLocal(hour: number, minute: number, second = 0): number {
  const now = new Date();
  return new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate(),
    hour,
    minute,
    second,
  ).getTime();
}

function entry(
  lane: TimelineLane,
  hour: number,
  minute: number,
  title: string,
  target: TimelineRef,
  until?: { readonly hour: number; readonly minute: number },
): TimelineEntry {
  return {
    at: atLocal(hour, minute),
    until: until == null ? null : atLocal(until.hour, until.minute),
    lane,
    title,
    target,
  };
}

function agentEvent(seq: number): TimelineRef {
  return { kind: "agent_event", agent: BACKEND, seq };
}

/**
 * Realistic ~2.5 hour task timeline with all six lanes (~40 entries).
 */
export function sampleTaskTimeline(
  taskId: string,
  truncated = false,
): TaskTimeline {
  const entries: TimelineEntry[] = [
    entry("checkpoint", 10, 0, "Before work started", {
      kind: "checkpoint",
      checkpoint: 1,
    }),
    entry("turn", 10, 0, "Plan the orders API", agentEvent(1), {
      hour: 10,
      minute: 10,
    }),
    entry("tool_call", 10, 3, "Read orders.openapi.yaml", agentEvent(2)),
    entry("tool_call", 10, 6, "Read crates/orders/SUMMARY.md", agentEvent(3)),
    entry("command", 10, 8, "cargo test -p orders --offline", {
      kind: "command",
      command: "cmd-1",
    }, { hour: 10, minute: 9 }),
    entry("turn", 10, 12, "Model and migration", agentEvent(4), {
      hour: 10,
      minute: 28,
    }),
    entry("tool_call", 10, 16, "Edit crates/orders/src/model.rs", agentEvent(5)),
    entry("checkpoint", 10, 22, "After step 1 · model + migration", {
      kind: "checkpoint",
      checkpoint: 2,
    }),
    entry("tool_call", 10, 25, "Write migrations/0008_orders.sql", agentEvent(6)),
    entry("command", 10, 28, "sqlx migrate run", {
      kind: "command",
      command: "cmd-2",
    }, { hour: 10, minute: 29 }),
    entry("message", 10, 32, "Question to coordinator", {
      kind: "message",
      message: "msg-1",
    }),
    entry("turn", 10, 38, "Handlers", agentEvent(7), {
      hour: 11,
      minute: 0,
    }),
    entry("tool_call", 10, 42, "Edit crates/orders/src/api/create.rs", agentEvent(8)),
    entry("tool_call", 10, 48, "Edit crates/orders/src/api/get.rs", agentEvent(9)),
    entry("command", 10, 52, "cargo test -p orders", {
      kind: "command",
      command: "cmd-3",
    }, { hour: 10, minute: 54 }),
    entry("tool_call", 10, 56, "Edit crates/orders/src/api/list.rs", agentEvent(10)),
    entry("message", 11, 2, "Currency is required on POST /orders", {
      kind: "message",
      message: "msg-2",
    }),
    entry("turn", 11, 8, "Validation", agentEvent(11), {
      hour: 11,
      minute: 24,
    }),
    entry("tool_call", 11, 12, "Edit crates/orders/src/validate.rs", agentEvent(12)),
    entry("command", 11, 18, "cargo test -p orders", {
      kind: "command",
      command: "cmd-4",
    }, { hour: 11, minute: 20 }),
    entry("checkpoint", 11, 26, "After step 2 · handlers", {
      kind: "checkpoint",
      checkpoint: 3,
    }),
    entry("turn", 11, 30, "Idempotency keys", agentEvent(13), {
      hour: 11,
      minute: 48,
    }),
    entry("tool_call", 11, 34, "Edit crates/orders/src/api/create.rs", agentEvent(14)),
    entry("tool_call", 11, 40, "Read contracts/orders.openapi.yaml", agentEvent(15)),
    entry("command", 11, 44, "cargo clippy -p orders", {
      kind: "command",
      command: "cmd-5",
    }, { hour: 11, minute: 46 }),
    entry("message", 11, 50, "Contract changed v3 → v4", {
      kind: "message",
      message: "msg-3",
    }),
    entry("turn", 11, 54, "Contract tests", agentEvent(16), {
      hour: 12,
      minute: 10,
    }),
    entry("tool_call", 12, 0, "Edit crates/orders/tests/contract.rs", agentEvent(17)),
    entry("command", 12, 4, "cargo test -p orders", {
      kind: "command",
      command: "cmd-6",
    }, { hour: 12, minute: 6 }),
    entry("tool_call", 12, 8, "Edit crates/orders/src/validate.rs", agentEvent(18)),
    entry("command", 12, 12, "sqlx migrate run", {
      kind: "command",
      command: "cmd-7",
    }, { hour: 12, minute: 13 }),
    entry("turn", 12, 16, "Currency required", agentEvent(19), {
      hour: 12,
      minute: 28,
    }),
    entry("tool_call", 12, 20, "Edit crates/orders/src/api/create.rs", agentEvent(20)),
    entry("message", 12, 24, "Please re-run the contract tests", {
      kind: "message",
      message: "msg-4",
    }),
    entry("command", 12, 28, "cargo test -p orders", {
      kind: "command",
      command: "cmd-8",
    }, { hour: 12, minute: 31 }),
    entry("checkpoint", 12, 32, "After step 3 · validation", {
      kind: "checkpoint",
      checkpoint: 4,
    }),
    entry("review", 12, 34, "Sent back", { kind: "status" }),
    entry("turn", 12, 35, "Fix remaining contract test", agentEvent(21), {
      hour: 12,
      minute: 40,
    }),
    entry("tool_call", 12, 36, "Edit crates/orders/tests/contract.rs", agentEvent(22)),
    entry("command", 12, 38, "cargo test -p orders", {
      kind: "command",
      command: "cmd-9",
    }, { hour: 12, minute: 39 }),
    entry("review", 12, 40, "Done", { kind: "status" }),
  ];
  entries.sort((a, b) => a.at - b.at);
  return {
    task: taskId,
    from: atLocal(10, 0),
    to: atLocal(12, 40),
    entries,
    truncated,
  };
}

export function emptyTaskTimeline(taskId: string): TaskTimeline {
  return {
    task: taskId,
    from: null,
    to: null,
    entries: [],
    truncated: false,
  };
}

export function timelineForTask(
  taskId: string,
  truncated: boolean,
): TaskTimeline {
  if (taskId === REVIEW_TASK_TODO) {
    return emptyTaskTimeline(taskId);
  }
  if (taskId === REVIEW_TASK_CHECKPOINTS) {
    return sampleTaskTimeline(taskId, truncated);
  }
  return sampleTaskTimeline(taskId, truncated);
}
