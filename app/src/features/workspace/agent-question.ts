import { cleanup, computed, effect, signal, untracked } from "nsh";
import {
  listQuestions,
  type DaemonClient,
} from "../../api";
import type { Agent, Event, ProjectId, QuestionDto } from "../../generated";
import {
  openQuestionForAsker,
  questionWaitLabel,
  type QuestionWaitLabel,
} from "../questions";

const QUESTIONS_PAGE_SIZE = 50;

/**
 * Open questions for the selected agent, refreshed on `question_changed`.
 */
export function createAgentQuestions(options: {
  readonly client: () => DaemonClient | undefined;
  readonly agent: () => Agent | null;
}) {
  const questions = signal<QuestionDto[]>([]);
  let generation = 0;

  async function load(): Promise<void> {
    const client = untracked(() => options.client());
    const agent = untracked(() => options.agent());
    if (client == null || agent == null) {
      questions.set([]);
      return;
    }
    const gen = ++generation;
    try {
      const rows = await listQuestions(
        client,
        agent.project_id,
        true,
        QUESTIONS_PAGE_SIZE,
      );
      if (gen !== generation) {
        return;
      }
      questions.set(rows);
    } catch {
      if (gen !== generation) {
        return;
      }
      questions.set([]);
    }
  }

  // By id: a saved agent is a new object with the same questions.
  const shownAgent = computed(() => options.agent()?.id ?? null);

  effect(() => {
    shownAgent();
    const agent = untracked(options.agent);
    const client = options.client();
    let stale = false;
    // Reset and load after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (stale) {
        return;
      }
      questions.set([]);
      if (agent != null && client != null) {
        void load();
      }
    });
    if (agent == null || client == null) {
      cleanup(() => {
        stale = true;
      });
      return;
    }
    const project: ProjectId = agent.project_id;
    const unsubscribe = client.subscribe((event: Event) => {
      if (event.type === "question_changed" && event.project === project) {
        void load();
      }
    });
    cleanup(() => {
      stale = true;
      generation += 1;
      unsubscribe();
    });
  });

  return {
    openQuestion(): QuestionDto | undefined {
      const agent = options.agent();
      if (agent == null) {
        return undefined;
      }
      return openQuestionForAsker(agent.id, questions());
    },
    waitLabel(): QuestionWaitLabel | null {
      const agent = options.agent();
      if (agent == null) {
        return null;
      }
      return questionWaitLabel(agent.id, questions());
    },
  };
}
