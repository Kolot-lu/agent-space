import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { AgentEvent } from "../src/generated";
import { ActivityRow, buildTranscriptItems } from "../src/features/workspace";
import { LogView } from "../src/ui";

const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

const EVENTS: AgentEvent[] = [
  { agent_id: AGENT, seq: 1, at: 1, kind: { type: "started" } },
  {
    agent_id: AGENT,
    seq: 2,
    at: 2,
    kind: { type: "user_message", text: "Please fix the checkout total" },
  },
  {
    agent_id: AGENT,
    seq: 3,
    at: 3,
    kind: { type: "assistant_text", text: "Hello world long text wraps here" },
  },
  {
    agent_id: AGENT,
    seq: 4,
    at: 4,
    kind: { type: "assistant_text", text: " and continues" },
  },
  { agent_id: AGENT, seq: 5, at: 5, kind: { type: "thought", text: "thinking…" } },
  {
    agent_id: AGENT,
    seq: 6,
    at: 6,
    kind: {
      type: "tool_call",
      call_id: "c1",
      title: "Read file",
      tool_kind: "read",
    },
  },
  {
    agent_id: AGENT,
    seq: 7,
    at: 7,
    kind: {
      type: "tool_result",
      call_id: "c1",
      status: "completed",
      output: "ok body",
    },
  },
  {
    agent_id: AGENT,
    seq: 8,
    at: 8,
    kind: {
      type: "plan",
      entries: [{ content: "Ship UI", status: "in_progress" }],
    },
  },
  {
    agent_id: AGENT,
    seq: 9,
    at: 9,
    kind: { type: "permission_requested", request_id: "perm-1" },
  },
  {
    agent_id: AGENT,
    seq: 10,
    at: 10,
    kind: {
      type: "usage",
      usage: { input: 1, output: 2, cache_read: 0, cache_write: 0 },
    },
  },
  {
    agent_id: AGENT,
    seq: 11,
    at: 11,
    kind: { type: "turn_finished", stop_reason: "end_turn" },
  },
  { agent_id: AGENT, seq: 12, at: 12, kind: { type: "error", message: "boom" } },
  { agent_id: AGENT, seq: 13, at: 13, kind: { type: "exited", exit_code: 0 } },
];

const rows = buildTranscriptItems(EVENTS);

/** Static render of grouped transcript kinds for content snapshots. */
mount(() => (
  <Window id="main">
    <View class="flex-1 p-4" style={{ height: 640, width: 720 }}>
      <LogView
        testID="kinds-log"
        class="flex-1"
        lines={rows}
        estimatedItemSize={28}
        followEnd={false}
        selectable
      >
        {(item) => <ActivityRow item={item as () => (typeof rows)[number]} />}
      </LogView>
    </View>
  </Window>
));
