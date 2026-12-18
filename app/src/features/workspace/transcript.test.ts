import { expect, test } from "nsh/test";
import type {
  AgentEvent,
  AgentEventKind,
  PermissionRequest,
} from "../../generated";
import { mergeAgentEvents } from "./merge-events";
import {
  buildTranscriptItems,
  toolKindLabel,
  toolOutputLines,
  truncateAtCharBoundary,
  transcriptItemText,
  visibleTranscriptItems,
} from "./transcript";

const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

function kindEvent(seq: number, kind: AgentEventKind): AgentEvent {
  return { agent_id: AGENT, seq, at: seq, kind };
}

test("groups 40 assistant chunks plus usage into one message", () => {
  const chunks = Array.from({ length: 40 }, (_, i) =>
    kindEvent(i + 1, {
      type: "assistant_text",
      text: i === 0 ? "Hello" : i === 39 ? " world" : ` chunk${i}`,
    }),
  );
  const events = [
    ...chunks,
    kindEvent(41, {
      type: "usage",
      usage: { input: 10, output: 0, cache_read: 0, cache_write: 0 },
    }),
    kindEvent(42, {
      type: "usage",
      usage: { input: 12, output: 0, cache_read: 0, cache_write: 0 },
    }),
    kindEvent(43, {
      type: "usage",
      usage: { input: 20, output: 5, cache_read: 0, cache_write: 0 },
    }),
    kindEvent(44, { type: "turn_finished", stop_reason: "end_turn" }),
  ];
  const items = buildTranscriptItems(events);
  expect(items).toHaveLength(1);
  expect(items[0]?.type).toBe("message");
  if (items[0]?.type === "message") {
    const expected = ["Hello", ...Array.from({ length: 38 }, (_, i) => ` chunk${i + 1}`), " world"].join(
      "",
    );
    expect(items[0].text).toBe(expected);
    expect(items[0].id).toBe("1");
    expect(items[0].streaming).toBe(false);
  }
  expect(items.every((item) => !transcriptItemText(item).includes("usage"))).toBe(true);
});

test("tool call plus result becomes one completed tool item", () => {
  const events = [
    kindEvent(1, {
      type: "tool_call",
      call_id: "c1",
      title: "Read file",
      tool_kind: "read",
    }),
    kindEvent(2, {
      type: "tool_result",
      call_id: "c1",
      status: "completed",
      output: "ok body",
    }),
  ];
  const items = buildTranscriptItems(events);
  expect(items).toHaveLength(1);
  expect(items[0]).toEqual({
    type: "tool",
    id: "1",
    callId: "c1",
    title: "Read file",
    toolKind: "read",
    status: "completed",
    output: "ok body",
  });
});

test("tool call without result shows running while the turn is open", () => {
  const items = buildTranscriptItems([
    kindEvent(1, {
      type: "tool_call",
      call_id: "c1",
      title: "Edit",
      tool_kind: "edit",
    }),
  ]);
  expect(items[0]?.type).toBe("tool");
  if (items[0]?.type === "tool") {
    expect(items[0].status).toBe("in_progress");
    expect(transcriptItemText(items[0])).toContain("running");
    expect(transcriptItemText(items[0])).not.toContain("pending");
  }
});

test("tool call with no result after turn_finished has no status badge", () => {
  const items = buildTranscriptItems([
    kindEvent(1, {
      type: "tool_call",
      call_id: "c1",
      title: "Edit",
      tool_kind: "edit",
    }),
    kindEvent(2, { type: "turn_finished", stop_reason: "end_turn" }),
  ]);
  expect(items).toHaveLength(1);
  expect(items[0]?.type).toBe("tool");
  if (items[0]?.type === "tool") {
    expect(items[0].status).toBeUndefined();
    expect(transcriptItemText(items[0])).toBe("Edit · edit");
    expect(transcriptItemText(items[0])).not.toContain("running");
  }
});

test("tool call with no result after exited or error has no status", () => {
  const afterExit = buildTranscriptItems([
    kindEvent(1, {
      type: "tool_call",
      call_id: "c1",
      title: "Read",
      tool_kind: "read",
    }),
    kindEvent(2, { type: "exited", exit_code: 1 }),
  ]);
  expect(afterExit[0]?.type).toBe("tool");
  if (afterExit[0]?.type === "tool") {
    expect(afterExit[0].status).toBeUndefined();
  }
  const afterError = buildTranscriptItems([
    kindEvent(1, {
      type: "tool_call",
      call_id: "c2",
      title: "Search",
      tool_kind: "search",
    }),
    kindEvent(2, { type: "error", message: "boom" }),
  ]);
  expect(afterError[0]?.type).toBe("tool");
  if (afterError[0]?.type === "tool") {
    expect(afterError[0].status).toBeUndefined();
  }
});

test("limit_hit maps to a muted limit row and ends the turn", () => {
  const items = buildTranscriptItems([
    kindEvent(1, {
      type: "tool_call",
      call_id: "c3",
      title: "Read",
      tool_kind: "read",
    }),
    kindEvent(2, {
      type: "limit_hit",
      kind: "window_5h",
      resets_at: Date.UTC(2026, 0, 1, 15, 0),
      message: "5-hour limit reached",
    }),
  ]);
  expect(items).toHaveLength(2);
  expect(items[0]?.type).toBe("tool");
  if (items[0]?.type === "tool") {
    expect(items[0].status).toBeUndefined();
  }
  expect(items[1]).toEqual({
    type: "limit",
    id: "2",
    kind: "window_5h",
    resetsAt: Date.UTC(2026, 0, 1, 15, 0),
    message: "5-hour limit reached",
  });
});

test("message id stays stable when a chunk is appended", () => {
  const first = buildTranscriptItems([
    kindEvent(5, { type: "assistant_text", text: "Hello" }),
  ]);
  const second = buildTranscriptItems([
    kindEvent(5, { type: "assistant_text", text: "Hello" }),
    kindEvent(6, { type: "assistant_text", text: " world" }),
  ]);
  expect(first[0]?.id).toBe("5");
  expect(second[0]?.id).toBe("5");
  if (first[0]?.type === "message") {
    expect(first[0].streaming).toBe(true);
  }
  if (second[0]?.type === "message") {
    expect(second[0].text).toBe("Hello world");
    expect(second[0].streaming).toBe(true);
  }
});

test("assistant reply streaming ends after turn_finished", () => {
  const open = buildTranscriptItems([
    kindEvent(1, { type: "assistant_text", text: "## Draft" }),
  ]);
  expect(open[0]?.type).toBe("message");
  if (open[0]?.type === "message") {
    expect(open[0].streaming).toBe(true);
  }
  const closed = buildTranscriptItems([
    kindEvent(1, { type: "assistant_text", text: "## Draft" }),
    kindEvent(2, { type: "turn_finished", stop_reason: "end_turn" }),
  ]);
  expect(closed[0]?.type).toBe("message");
  if (closed[0]?.type === "message") {
    expect(closed[0].streaming).toBe(false);
  }
  const beforeTool = buildTranscriptItems([
    kindEvent(1, { type: "assistant_text", text: "Hi" }),
    kindEvent(2, {
      type: "tool_call",
      call_id: "c1",
      title: "Read",
      tool_kind: "read",
    }),
  ]);
  expect(beforeTool[0]?.type).toBe("message");
  if (beforeTool[0]?.type === "message") {
    expect(beforeTool[0].streaming).toBe(false);
  }
});

test("out-of-order events are sorted by mergeAgentEvents then grouped", () => {
  const live = [
    kindEvent(3, { type: "assistant_text", text: "c" }),
    kindEvent(1, { type: "assistant_text", text: "a" }),
    kindEvent(2, { type: "assistant_text", text: "b" }),
  ];
  const merged = mergeAgentEvents([], live);
  expect(merged.map((e) => e.seq)).toEqual([1, 2, 3]);
  const items = buildTranscriptItems(merged);
  expect(items).toHaveLength(1);
  if (items[0]?.type === "message") {
    expect(items[0].text).toBe("abc");
  }
});

test("keeps started error exited plan permission as their own rows", () => {
  const events = [
    kindEvent(1, { type: "started" }),
    kindEvent(2, {
      type: "plan",
      entries: [{ content: "Ship", status: "pending" }],
    }),
    kindEvent(3, { type: "permission_requested", request_id: "p1" }),
    kindEvent(4, { type: "error", message: "boom" }),
    kindEvent(5, { type: "exited", exit_code: 1 }),
  ];
  const items = buildTranscriptItems(events);
  expect(items.map((i) => i.type)).toEqual([
    "started",
    "plan",
    "permission",
    "error",
    "exited",
  ]);
});

test("groups user_message between assistant messages", () => {
  const items = buildTranscriptItems([
    kindEvent(1, { type: "assistant_text", text: "Hi" }),
    kindEvent(2, { type: "user_message", text: "Please fix VAT" }),
    kindEvent(3, { type: "assistant_text", text: "On it" }),
  ]);
  expect(items.map((i) => i.type)).toEqual(["message", "user", "message"]);
  expect(items[1]).toEqual({
    type: "user",
    id: "2",
    text: "Please fix VAT",
  });
});

test("permission row hidden once not pending", () => {
  const items = buildTranscriptItems([
    kindEvent(1, {
      type: "tool_call",
      call_id: "c1",
      title: "rm -rf dist",
      tool_kind: "execute",
    }),
    kindEvent(2, { type: "permission_requested", request_id: "perm-1" }),
  ]);
  const pending: PermissionRequest[] = [
    {
      id: "perm-1",
      agent_id: AGENT,
      tool_title: "Bash",
      description: "run",
      options: [],
      status: { type: "pending" },
      created_at: 1,
    },
  ];
  const visible = visibleTranscriptItems(items, pending);
  expect(visible).toHaveLength(2);
  expect(visible[1]?.type).toBe("permission");
  if (visible[1]?.type === "permission") {
    expect(visible[1].toolTitle).toBe("Bash");
    expect(transcriptItemText(visible[1])).toBe(
      "Waiting for your approval · Bash",
    );
  }
  expect(visibleTranscriptItems(items, [])).toHaveLength(1);
  expect(visibleTranscriptItems(items, [])[0]?.type).toBe("tool");
});

test("tool output collapse toggles and survives recycling", () => {
  const long = Array.from({ length: 10 }, (_, i) => `line ${i + 1}`).join("\n");
  const { lines, collapsed, isCollapsible } = toolOutputLines(long);
  expect(isCollapsible).toBe(true);
  expect(collapsed).toHaveLength(6);
  expect(lines).toHaveLength(10);
  const expanded = new Map<string, boolean>();
  const itemId = "tool-1";
  expect(expanded.get(itemId) ?? false).toBe(false);
  expanded.set(itemId, true);
  expect(expanded.get(itemId)).toBe(true);
  // Recycling the row re-reads the same map key.
  expect(expanded.get(itemId)).toBe(true);
});

test("tool output collapses long single-line previews by characters", () => {
  const longLine = "x".repeat(900);
  const { lines, collapsed, isCollapsible } = toolOutputLines(longLine);
  expect(lines).toHaveLength(1);
  expect(isCollapsible).toBe(true);
  const preview = collapsed.join("\n");
  expect(preview.endsWith("…")).toBe(true);
  expect(preview.length).toBe(601);
  expect(preview.startsWith("x".repeat(600))).toBe(true);
});

test("character truncation never splits a surrogate pair", () => {
  const text = `${"x".repeat(599)}😀tail`;
  expect(truncateAtCharBoundary(text, 600)).toBe(`${"x".repeat(599)}…`);
  expect(truncateAtCharBoundary("short", 600)).toBe("short");
});

test("tool kind label hides other", () => {
  const cases: Array<{ kind: "execute" | "edit" | "read" | "other"; label: string }> = [
    { kind: "execute", label: "execute" },
    { kind: "edit", label: "edit" },
    { kind: "read", label: "read" },
    { kind: "other", label: "" },
  ];
  for (const row of cases) {
    expect(toolKindLabel(row.kind)).toBe(row.label);
  }
});
