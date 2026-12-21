import { View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent, AgentEvent } from "../../../generated";
import { Button } from "../../../ui";
import { SAMPLE_AGENTS } from "../sample-agents";
import { createFeedFakeDaemon } from "./feed-fake";
import { FeedScreen } from "./feed-screen";
import {
  FEED_COORD,
  FEED_POLICY,
  FEED_PROJECT,
  FEED_RUNNING,
  FEED_TASKS,
} from "./feed-fixtures";

const T0 = 1_700_000_200_000;
const USER_TEXT = "Please add catalog search.";
const REPLY_HEAD = "backend will add catalog search";
const CHUNK_COUNT = 24;

/**
 * Feed harness: first user message, then a streamed coordinator turn.
 */
export function mountFeedStreamHarness(): void {
  function Harness() {
    const ready = signal(false);
    const coordinator = signal<Agent>({
      ...FEED_COORD,
      status: { type: "idle" },
    });
    const timeline = signal<AgentEvent[]>([
      {
        agent_id: FEED_COORD.id,
        seq: 1,
        at: T0,
        kind: { type: "user_message", text: USER_TEXT },
      },
    ]);
    const daemon = createFeedFakeDaemon((command, id, replyOk) => {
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
      if (command.type === "get_autonomy") {
        replyOk(id, {
          type: "autonomy",
          policy: FEED_POLICY,
          state: FEED_RUNNING,
          tokens_used: 0,
          minutes_used: 0,
        });
        return true;
      }
      if (command.type === "tail_events") {
        const events = untracked(() => timeline())
          .filter(
            (event) =>
              event.agent_id === command.agent && event.seq > command.after_seq,
          )
          .slice(0, command.limit);
        replyOk(id, { type: "agent_events", events });
        return true;
      }
      return false;
    });

    function append(kind: AgentEvent["kind"]): AgentEvent {
      const current = untracked(() => timeline());
      const last = current[current.length - 1];
      const event: AgentEvent = {
        agent_id: FEED_COORD.id,
        seq: (last?.seq ?? 0) + 1,
        at: T0 + ((last?.seq ?? 0) + 1) * 10,
        kind,
      };
      timeline.set([...current, event]);
      return event;
    }

    function saveCoordinator(status: Agent["status"], tokens: number): void {
      const next: Agent = {
        ...untracked(() => coordinator()),
        status,
        token_usage: {
          input: tokens,
          output: tokens,
          cache_read: 0,
          cache_write: 0,
        },
      };
      coordinator.set(next);
      daemon.pushEvent({ type: "agent_saved", agent: next });
    }

    function streamTurn(): void {
      saveCoordinator({ type: "running" }, 10);
      for (let i = 0; i < CHUNK_COUNT; i += 1) {
        const text = i === 0 ? `${REPLY_HEAD}, then ` : `chunk-${i} `;
        const event = append({ type: "assistant_text", text });
        daemon.pushEvent({ type: "agent_event_appended", event });
        if (i === 8 || i === 16) {
          saveCoordinator({ type: "running" }, 20 + i);
          daemon.pushEvent({
            type: "autonomy_changed",
            project: FEED_PROJECT.id,
          });
        }
      }
    }

    function finishTurn(): void {
      const usage = append({
        type: "usage",
        usage: { input: 40, output: 80, cache_read: 0, cache_write: 0 },
      });
      daemon.pushEvent({ type: "agent_event_appended", event: usage });
      const done = append({ type: "turn_finished", stop_reason: "end_turn" });
      daemon.pushEvent({ type: "agent_event_appended", event: done });
      saveCoordinator({ type: "idle" }, 80);
      daemon.pushEvent({
        type: "feed_appended",
        entry: {
          id: "cccccccc-cccc-4ccc-8ccc-cccccccccc10",
          project: FEED_PROJECT.id,
          at: T0 + 9_000,
          kind: { kind: "status" },
          author: FEED_COORD.id,
          text: "Catalog search is underway.",
        },
      });
    }

    daemon.start(() => ready.set(true));
    return (
      <View class="flex-1">
        <View class="flex-row flex-wrap gap-2 px-2 py-1 border-b border-border flex-none">
          <Button
            label="Stream turn"
            size="sm"
            testID="feed-stream-harness-stream"
            onPress={() => streamTurn()}
          />
          <Button
            label="Finish turn"
            size="sm"
            testID="feed-stream-harness-finish"
            onPress={() => finishTurn()}
          />
        </View>
        <If when={ready()}>
          <View class="flex-1 min-h-0">
            <FeedScreen
              project={FEED_PROJECT}
              client={daemon.client}
              coordinator={coordinator()}
              agents={SAMPLE_AGENTS}
              tasks={FEED_TASKS}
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
}
