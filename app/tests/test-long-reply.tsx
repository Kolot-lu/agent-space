import { Text, View, effect, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { AgentEvent, AgentEventKind } from "../src/generated";
import { Button } from "../src/ui";
import { createAgentTranscript } from "../src/features/workspace/agent-transcript";
import { createFeedFakeDaemon } from "../src/features/workspace/feed/feed-fake";
import { FEED_COORD, FEED_PROJECT } from "../src/features/workspace/feed/feed-fixtures";
import { FeedScreen } from "../src/features/workspace/feed/feed-screen";

const PIECES = 500;

function make(seq: number, kind: AgentEventKind): AgentEvent {
  return { agent_id: FEED_COORD.id, seq, at: 1_700_000_000_000 + seq, kind };
}

/**
 * The Feed with a long history and a reply that arrives in many small pieces. A second
 * reader of the same timeline counts how often it is drawn.
 */
function Harness() {
  const history = Array.from({ length: 2_000 }, (_, index) =>
    make(index + 1, { type: "user_message", text: `Message ${index + 1}` }),
  );
  const ready = signal(false);
  const sent = signal(0);
  const draws = signal(0);
  const daemon = createFeedFakeDaemon((command, id, replyOk) => {
    if (command.type === "tail_events") {
      const events = history.slice(command.after_seq, command.after_seq + command.limit);
      replyOk(id, { type: "agent_events", events });
      return true;
    }
    if (command.type === "list_feed") {
      replyOk(id, { type: "feed", entries: [] });
      return true;
    }
    if (command.type === "list_reports") {
      replyOk(id, { type: "reports", reports: [] });
      return true;
    }
    if (command.type === "list_questions") {
      replyOk(id, { type: "questions", questions: [] });
      return true;
    }
    return false;
  });
  const watched = createAgentTranscript({
    client: () => daemon.client,
    agentId: () => (ready() ? FEED_COORD.id : null),
  });
  effect(() => {
    const last = watched.transcript().items.at(-1);
    if (last?.type === "message") {
      queueMicrotask(() => draws.set(untracked(draws) + 1));
    }
  });

  function stream(): void {
    const next = untracked(sent) + 1;
    sent.set(next);
    const event = make(history.length + next, { type: "assistant_text", text: `piece${next}; ` });
    daemon.pushEvent({ type: "agent_event_appended", event });
    if (next < PIECES) {
      setTimeout(stream, 10);
    }
  }

  const shown = (): string => {
    const last = watched.transcript().items.at(-1);
    return last?.type === "message" && last.text.includes(`piece${PIECES};`) ? "whole" : "part";
  };

  daemon.start(() => ready.set(true));
  return (
    <View class="flex-1">
      <View class="flex-row gap-2 px-2 py-1 flex-none">
        <Button label="Stream" size="sm" testID="harness-stream" onPress={stream} />
        <Text>{`sent ${sent()}`}</Text>
        <Text>{`draws ${draws()}`}</Text>
        <Text>{`reply ${shown()}`}</Text>
      </View>
      <If when={ready()}>
        <View class="flex-1 min-h-0">
          <FeedScreen
            project={FEED_PROJECT}
            client={daemon.client}
            coordinator={FEED_COORD}
            agents={[FEED_COORD]}
            tasks={[]}
            pending={[]}
            onSend={() => undefined}
            onOpenTask={() => undefined}
          />
        </View>
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
