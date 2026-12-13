import { expect, test } from "nsh/test";
import type { AgentEvent, AgentEventKind } from "../../generated";
import { activityRowText, buildActivityRows } from "./activity-row";

const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

function kindEvent(seq: number, kind: AgentEventKind): AgentEvent {
  return { agent_id: AGENT, seq, at: seq, kind };
}

const KINDS: AgentEventKind[] = [
  { type: "started" },
  { type: "assistant_text", text: "Hello world" },
  { type: "thought", text: "thinking…" },
  { type: "tool_call", call_id: "c1", title: "Read file", tool_kind: "read" },
  { type: "tool_result", call_id: "c1", status: "completed", output: "ok body" },
  {
    type: "plan",
    entries: [{ content: "Ship UI", status: "in_progress" }],
  },
  { type: "permission_requested", request_id: "p1" },
  {
    type: "usage",
    usage: { input: 1, output: 2, cache_read: 0, cache_write: 0 },
  },
  { type: "turn_finished", stop_reason: "end_turn" },
  { type: "error", message: "boom" },
  { type: "exited", exit_code: 0 },
];

for (const kind of KINDS) {
  test(`activityRowText covers ${kind.type}`, () => {
    const text = activityRowText(kind, kind.type === "tool_call" ? "completed" : undefined);
    expect(text.length).toBeGreaterThan(0);
    if (kind.type === "assistant_text") {
      expect(text).toBe("Hello world");
    }
    if (kind.type === "tool_call") {
      expect(text).toContain("Read file");
      expect(text).toContain("ok");
    }
    if (kind.type === "permission_requested") {
      expect(text).toContain("Permission");
      expect(text).toContain("p1");
    }
  });
}

test("buildActivityRows pairs tool_result with tool_call by call_id", () => {
  const events = [
    kindEvent(1, {
      type: "tool_call",
      call_id: "c1",
      title: "Edit",
      tool_kind: "edit",
    }),
    kindEvent(2, {
      type: "tool_result",
      call_id: "c1",
      status: "failed",
      output: "nope",
    }),
  ];
  const rows = buildActivityRows(events);
  expect(rows).toHaveLength(1);
  expect(rows[0]?.toolStatus).toBe("failed");
  expect(rows[0]?.toolOutput).toBe("nope");
  expect(rows[0]?.event.kind.type).toBe("tool_call");
});
