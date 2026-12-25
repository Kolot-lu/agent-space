import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { AgentEvent } from "../src/generated";
import {
  ActivityRow,
  buildTranscriptItems,
  visibleTranscriptItems,
} from "../src/features/workspace";
import { LogView } from "../src/ui";

const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

function buildEvents(): AgentEvent[] {
  const events: AgentEvent[] = [];
  let seq = 0;
  for (let turn = 1; turn <= 12; turn += 1) {
    seq += 1;
    events.push({
      agent_id: AGENT,
      seq,
      at: seq,
      kind: { type: "user_message", text: `Question ${turn}: please check the build.` },
    });
    seq += 1;
    events.push({
      agent_id: AGENT,
      seq,
      at: seq,
      kind: {
        type: "assistant_text",
        text: `Answer ${turn}: I looked at the build and everything passes.\nNothing else needs changing here.`,
      },
    });
  }
  return events;
}

/** Long transcript in the shared timeline list, for jump-to-latest tests and shots. */
function Harness() {
  const rows = visibleTranscriptItems(buildTranscriptItems(buildEvents()), []);
  return (
    <View testID="jump-root" class="flex-1 bg-background px-5 py-3">
      <LogView
        testID="jump-log"
        class="flex-1 min-h-0"
        lines={rows}
        estimatedItemSize={56}
        followEnd
        selectable
        tone="page"
      >
        {(item) => (
          <ActivityRow item={item as () => (typeof rows)[number]} />
        )}
      </LogView>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <View style={{ width: 720, height: 600 }}>
      <Harness />
    </View>
  </Window>
));
