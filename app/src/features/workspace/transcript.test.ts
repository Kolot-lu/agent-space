import { expect, test } from "nsh/test";
import type { AgentEvent, AgentEventKind } from "../../generated";
import { mergeAgentEvents } from "./merge-events";
import { buildTranscriptItems, transcriptItemText } from "./transcript";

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
  if (second[0]?.type === "message") {
    expect(second[0].text).toBe("Hello world");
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
