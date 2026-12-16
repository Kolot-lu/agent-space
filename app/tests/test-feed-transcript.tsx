import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { AgentEvent } from "../src/generated";
import { ActivityRow, buildTranscriptItems } from "../src/features/workspace";
import { Button, LogView } from "../src/ui";

const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

const TABLE_LINES = [
  "| Col | Val |\n",
  "| --- | --- |\n",
  "| a   | 1   |\n",
  "| b   | 2   |\n",
];

const LIST_LINES = ["- first\n", "- second\n", "- third\n"];

function chunkReply(startSeq: number): AgentEvent[] {
  const parts: string[] = [
    "Here is the plan.\n\n",
    ...TABLE_LINES,
    "\nNext steps:\n",
    ...LIST_LINES,
  ];
  while (parts.length < 60) {
    parts.push(` more${parts.length}`);
  }
  return parts.map((text, i) => ({
    agent_id: AGENT,
    seq: startSeq + i,
    at: startSeq + i,
    kind: { type: "assistant_text" as const, text },
  }));
}

function buildHistory(): AgentEvent[] {
  const turn1 = chunkReply(1);
  const afterTurn1 = turn1.length + 1;
  return [
    { agent_id: AGENT, seq: 0, at: 0, kind: { type: "started" } },
    ...turn1,
    {
      agent_id: AGENT,
      seq: afterTurn1,
      at: afterTurn1,
      kind: {
        type: "tool_call",
        call_id: "t-read",
        title: "Read FeedWorking.dc.html",
        tool_kind: "read",
      },
    },
    {
      agent_id: AGENT,
      seq: afterTurn1 + 1,
      at: afterTurn1 + 1,
      kind: {
        type: "tool_result",
        call_id: "t-read",
        status: "completed",
        output: "design ok",
      },
    },
    {
      agent_id: AGENT,
      seq: afterTurn1 + 2,
      at: afterTurn1 + 2,
      kind: {
        type: "usage",
        usage: { input: 100, output: 0, cache_read: 0, cache_write: 0 },
      },
    },
    {
      agent_id: AGENT,
      seq: afterTurn1 + 3,
      at: afterTurn1 + 3,
      kind: { type: "turn_finished", stop_reason: "end_turn" },
    },
    {
      agent_id: AGENT,
      seq: afterTurn1 + 4,
      at: afterTurn1 + 4,
      kind: { type: "assistant_text", text: "Second turn: ready when you are." },
    },
    {
      agent_id: AGENT,
      seq: afterTurn1 + 5,
      at: afterTurn1 + 5,
      kind: { type: "turn_finished", stop_reason: "end_turn" },
    },
  ];
}

/**
 * Feed-style transcript: long streamed reply (≥ 60 chunks), a tool call, two turns.
 */
function Harness() {
  const events = signal<AgentEvent[]>(buildHistory());
  const rows = () => buildTranscriptItems(events());

  function appendChunk(): void {
    const list = events();
    const lastSeq = list[list.length - 1]?.seq ?? 0;
    events.set([
      ...list,
      {
        agent_id: AGENT,
        seq: lastSeq + 1,
        at: lastSeq + 1,
        kind: { type: "assistant_text", text: " +tail" },
      },
    ]);
  }

  return (
    <View testID="feed-transcript-root" class="flex-1 bg-background p-4 gap-2">
      <Button
        label="Append chunk"
        size="sm"
        testID="feed-transcript-append"
        onPress={appendChunk}
      />
      <LogView
        testID="feed-transcript-log"
        class="flex-1 min-h-0"
        lines={rows()}
        estimatedItemSize={48}
        followEnd
        selectable
      >
        {(item) => <ActivityRow item={item as () => ReturnType<typeof rows>[number]} />}
      </LogView>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <View style={{ width: 720, height: 900 }}>
      <Harness />
    </View>
  </Window>
));
