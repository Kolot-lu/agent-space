import { cleanup, computed, effect, signal, untracked } from "nsh";
import { listQuestions, type DaemonClient } from "../../api";
import type { ProjectId, QuestionDto } from "../../generated";

const QUESTION_LIMIT = 50;

/** When the question started to wait for the user. */
export function waitingSince(question: QuestionDto): number {
  return question.escalated_at ?? question.created_at;
}

/**
 * The questions the user has to answer, the longest waiting first; the questions of one
 * call stay together, in the order they were asked.
 */
export function forUser(questions: readonly QuestionDto[]): QuestionDto[] {
  return questions
    .filter((question) => question.status === "escalated")
    .sort(
      (a, b) =>
        waitingSince(a) - waitingSince(b) ||
        (a.group ?? a.id).localeCompare(b.group ?? b.id) ||
        (a.position ?? 0) - (b.position ?? 0),
    );
}

/** A project's questions for the user, read again on every `question_changed`. */
export function createUserQuestions(options: {
  readonly client: () => DaemonClient;
  readonly projectId: () => ProjectId;
}): () => readonly QuestionDto[] {
  const questions = signal<readonly QuestionDto[]>([]);
  // By value: a saved copy of the project has the same questions.
  const projectId = computed(() => options.projectId());

  effect(() => {
    const project = projectId();
    const client = options.client();
    let tick = 0;
    async function load(): Promise<void> {
      const mine = ++tick;
      try {
        const rows = await listQuestions(client, project, true, QUESTION_LIMIT);
        if (mine === tick) {
          questions.set(forUser(rows));
        }
      } catch {
        // The list on screen stays: a failed read says nothing about the questions.
      }
    }
    // Reset and load after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (untracked(questions).some((row) => row.project !== project)) {
        questions.set([]);
      }
      void load();
    });
    const unsubscribe = client.subscribe((event) => {
      if (event.type === "question_changed" && event.project === project) {
        void load();
      }
    });
    cleanup(() => {
      tick = Number.MAX_SAFE_INTEGER;
      unsubscribe();
    });
  });

  return questions;
}
