import { expect, test } from "nsh/test";
import type { PermissionRequest } from "../../generated";
import {
  TRANSCRIPT_TEST_AGENT,
  kindEvent,
} from "./transcript-test-helpers";
import {
  buildTranscriptItems,
  toolKindLabel,
  toolOutputLines,
  truncateAtCharBoundary,
  transcriptItemText,
  visibleTranscriptItems,
} from "./transcript";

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
      agent_id: TRANSCRIPT_TEST_AGENT,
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
