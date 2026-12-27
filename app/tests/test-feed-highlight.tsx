import { View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { Command, FeedEntryDto, QuestionDto } from "../src/generated";
import { FeedScreen } from "../src/features/workspace/feed/feed-screen";
import {
  FEED_COORD,
  FEED_POLICY,
  FEED_PROJECT,
  FEED_RUNNING,
} from "../src/features/workspace/feed/feed-fixtures";
import {
  ESCALATED_QUESTION,
  FEED_QUESTION_ENTRY,
} from "../src/features/workspace/feed/feed-question-fixtures";
import { Button } from "../src/ui";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

/** A history line of an older question beside one open question a notification points at. */
function Harness() {
  const target = signal<string | null>(null);
  const older: FeedEntryDto = {
    ...FEED_QUESTION_ENTRY,
    kind: { kind: "question", question: "older-question" },
    text: "An older question",
  };
  const open: QuestionDto[] = [ESCALATED_QUESTION];
  const fake = createFakeWorkspaceClient((command: Command) => {
    switch (command.type) {
      case "list_questions":
        return { type: "questions", questions: untracked(() => open) };
      case "list_feed":
        return { type: "feed", entries: [older] };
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

  return (
    <View class="flex-1 bg-background">
      <Button
        testID="highlight-notify"
        label="Press notification"
        onPress={() => target.set(ESCALATED_QUESTION.id)}
      />
      <If when={fake.ready()}>
        <FeedScreen
          project={FEED_PROJECT}
          client={fake.client}
          coordinator={FEED_COORD}
          agents={[]}
          tasks={[]}
          pending={[]}
          highlightQuestionId={target()}
          onSend={() => undefined}
          onOpenTask={() => undefined}
        />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
