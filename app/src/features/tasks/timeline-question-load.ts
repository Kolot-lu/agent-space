import { cleanup, computed, effect, signal, untracked } from "nsh";
import type { Event } from "../../generated";
import type { DaemonClient } from "../../api";
import type { QuestionDto, Task, TimelineEntry } from "../../generated";
import {
  loadTimelineQuestions,
  questionForTimelineEntry,
  type TimelineQuestionMatch,
} from "./timeline-questions";

/**
 * Loads mailbox questions for the open Timeline tab.
 */
export function createTimelineQuestionMatch(options: {
  readonly client: () => DaemonClient;
  readonly task: () => Task;
  readonly active: () => boolean;
}) {
  const match = signal<TimelineQuestionMatch | null>(null);
  let generation = 0;

  async function load(): Promise<void> {
    const gen = ++generation;
    try {
      const next = await loadTimelineQuestions(
        untracked(() => options.client()),
        untracked(() => options.task()),
      );
      if (gen !== generation) {
        return;
      }
      match.set(next);
    } catch {
      if (gen !== generation) {
        return;
      }
      match.set({ questions: [], messages: [] });
    }
  }

  // By id: saving the task must not read the questions again.
  const taskId = computed(() => options.task().id);
  const projectId = computed(() => options.task().project_id);
  const shownClient = computed(options.client);
  const active = computed(options.active);

  effect(() => {
    if (!active()) {
      return;
    }
    taskId();
    const project = projectId();
    const client = shownClient();
    void load();
    const unsubscribe = client.subscribe((event: Event) => {
      if (event.type === "question_changed" && event.project === project) {
        void load();
      }
    });
    cleanup(() => {
      generation += 1;
      unsubscribe();
    });
  });

  return {
    questionFor(entry: TimelineEntry | undefined): QuestionDto | null {
      if (entry == null) {
        return null;
      }
      return questionForTimelineEntry(entry, match()) ?? null;
    },
  };
}
