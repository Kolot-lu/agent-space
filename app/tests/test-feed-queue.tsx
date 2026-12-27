import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import type { Command, QueuedPromptDto } from "../src/generated";
import { FeedScreen } from "../src/features/workspace/feed/feed-screen";
import {
  FEED_COORD,
  FEED_POLICY,
  FEED_PROJECT,
  FEED_RUNNING,
} from "../src/features/workspace/feed/feed-fixtures";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

/** The Feed while the coordinator's turn runs: a message sent now is queued. */
function mountFeedQueue(): void {
  let queue: QueuedPromptDto[] = [];
  const fake = createFakeWorkspaceClient((command: Command) => {
    switch (command.type) {
      case "list_queued_prompts":
        return { type: "queued_prompts", prompts: queue };
      case "list_feed":
        return { type: "feed", entries: [] };
      case "list_reports":
        return { type: "reports", reports: [] };
      case "tail_events":
        return { type: "agent_events", events: [] };
      case "get_autonomy":
        return {
          type: "autonomy",
          policy: FEED_POLICY,
          state: FEED_RUNNING,
          tokens_used: 0,
          minutes_used: 0,
        };
      default:
        return null;
    }
  });

  mount(() => (
    <Window id="main">
      <View class="flex-1 bg-background">
        <If when={fake.ready()}>
          <FeedScreen
            project={FEED_PROJECT}
            client={fake.client}
            coordinator={{ ...FEED_COORD, status: { type: "running" } }}
            agents={[]}
            tasks={[]}
            pending={[]}
            onSend={async (text) => {
              queue = [
                { id: "00000000-0000-4000-8000-0000000000a1", agent: FEED_COORD.id, text, attachments: [], created_at: 0 },
              ];
              fake.client.inject({ type: "prompt_queue_changed", agent: FEED_COORD.id, prompts: queue });
              return { type: "queued_for_turn", prompt: queue[0]!.id, position: 1 };
            }}
            onOpenTask={() => undefined}
          />
        </If>
      </View>
    </Window>
  ));
}

mountFeedQueue();
