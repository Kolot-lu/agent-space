import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { QuestionBubble } from "../questions";
import { SAMPLE_AGENTS } from "../workspace/sample-agents";
import { TimelineLanes } from "./timeline-lanes";
import {
  MEMORY_QUESTION,
  TIMELINE_WITH_QUESTIONS,
  WAITING_QUESTION,
} from "./timeline-question-fixtures";

/**
 * Timeline shot with both an answered-from-memory bubble and a waiting bubble.
 */
function Harness() {
  const from = TIMELINE_WITH_QUESTIONS.from ?? 0;
  const to = TIMELINE_WITH_QUESTIONS.to ?? from;
  return (
    <View class="flex-1 bg-background p-4 gap-3">
      <TimelineLanes
        entries={TIMELINE_WITH_QUESTIONS.entries}
        from={from}
        to={to}
        playhead={to}
        selectedIndex={null}
        onSelect={() => undefined}
      />
      <QuestionBubble question={MEMORY_QUESTION} agents={SAMPLE_AGENTS} />
      <QuestionBubble question={WAITING_QUESTION} agents={SAMPLE_AGENTS} />
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
