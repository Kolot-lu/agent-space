import { View, mount } from "nsh";
import { Window } from "nsh/desktop";
import { SAMPLE_AGENTS } from "../workspace/sample-agents";
import { createQuestionFakeClient } from "../questions/question-fake-client";
import { TaskDetailTimelineHost } from "./task-detail-timeline-host";
import {
  MEMORY_QUESTION,
  TIMELINE_MESSAGES,
  TIMELINE_TASK,
  TIMELINE_WITH_QUESTIONS,
  WAITING_QUESTION,
} from "./timeline-question-fixtures";

/**
 * Timeline shot with a memory answer and a question waiting on the user.
 */
function TimelineQuestionShot() {
  const fake = createQuestionFakeClient((command) => {
    if (command.type === "get_task_timeline") {
      return {
        ok: { type: "task_timeline", timeline: TIMELINE_WITH_QUESTIONS },
      };
    }
    if (command.type === "list_questions") {
      return {
        ok: {
          type: "questions",
          questions: [MEMORY_QUESTION, WAITING_QUESTION],
        },
      };
    }
    if (command.type === "list_messages") {
      return { ok: { type: "messages", messages: TIMELINE_MESSAGES } };
    }
    return { ok: { type: "done" } };
  });
  return (
    <View class="flex-1 bg-background p-4">
      <If when={fake.ready()}>
        <TaskDetailTimelineHost
          task={TIMELINE_TASK}
          client={fake.client}
          active={true}
          fingerprint="shot"
          agents={SAMPLE_AGENTS}
        />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <TimelineQuestionShot />
  </Window>
));
