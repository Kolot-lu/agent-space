import { expect, test } from "nsh/test";
import { mergeAgentEvents } from "./merge-events";
import { kindEvent } from "./transcript-test-helpers";
import {
  buildTranscriptItems,
  transcriptItemText,
} from "./transcript";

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
    attachments: [],
    at: 2,
  });
});

test("a compaction signal adds no transcript row", () => {
  const items = buildTranscriptItems([
    kindEvent(1, { type: "assistant_text", text: "Before" }),
    kindEvent(2, { type: "compacted" }),
    kindEvent(3, { type: "assistant_text", text: "After" }),
  ]);
  expect(items.map((i) => i.type)).toEqual(["message", "message"]);
});
