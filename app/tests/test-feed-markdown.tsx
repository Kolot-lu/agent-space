import { View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { AgentEvent } from "../src/generated";
import { ActivityRow, buildTranscriptItems } from "../src/features/workspace";
import { Button, LogView } from "../src/ui";

const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

const MARKDOWN_REPLY = `## What's in the folder

**Nortantis** ships \`MapCreatorTest\`.

- first item
- second item

\`\`\`ts
export const answer = 42;
\`\`\`

| Role | Owns | Notes |
| --- | --- | --- |
| UI | Feed | Markdown |
| Core | Domain | Pure |

See [docs](https://example.com/docs).
`;

/**
 * Feed fixture: one long Markdown assistant reply (heading, list, code, table)
 * plus a streamed second reply that grows in place.
 */
function Harness() {
  const events = signal<AgentEvent[]>([
    { agent_id: AGENT, seq: 1, at: 1, kind: { type: "started" } },
    {
      agent_id: AGENT,
      seq: 2,
      at: 2,
      kind: { type: "assistant_text", text: MARKDOWN_REPLY },
    },
    {
      agent_id: AGENT,
      seq: 3,
      at: 3,
      kind: { type: "turn_finished", stop_reason: "end_turn" },
    },
    {
      agent_id: AGENT,
      seq: 4,
      at: 4,
      kind: { type: "assistant_text", text: "Streaming **bold" },
    },
  ]);
  const rows = () => buildTranscriptItems(events());

  function appendStreamChunk(): void {
    const list = events();
    const lastSeq = list[list.length - 1]?.seq ?? 0;
    events.set([
      ...list,
      {
        agent_id: AGENT,
        seq: lastSeq + 1,
        at: lastSeq + 1,
        kind: { type: "assistant_text", text: "** more" },
      },
    ]);
  }

  return (
    <View testID="feed-markdown-root" class="flex-1 bg-background p-4 gap-2">
      <Button
        label="Append stream"
        size="sm"
        testID="feed-markdown-append"
        onPress={appendStreamChunk}
      />
      <LogView
        testID="feed-markdown-log"
        class="flex-1 min-h-0"
        lines={rows()}
        estimatedItemSize={64}
        followEnd
        selectable
      >
        {(item) => (
          <ActivityRow item={item as () => ReturnType<typeof rows>[number]} />
        )}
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
