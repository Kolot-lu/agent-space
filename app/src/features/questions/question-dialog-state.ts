import { signal } from "nsh";
import type { QuestionDto } from "../../generated";

/** Which question the dialog was asked to show. */
export type QuestionDialogController = {
  readonly target: () => string | null;
  readonly open: (questionId: string) => void;
  readonly close: () => void;
};

export function createQuestionDialog(): QuestionDialogController {
  const target = signal<string | null>(null);
  return {
    target: () => target(),
    open: (questionId) => target.set(questionId),
    close: () => target.set(null),
  };
}

/** The questions of one `ask_user` call are one group, in the order of the list. */
export function questionGroups(questions: readonly QuestionDto[]): QuestionDto[][] {
  const groups = new Map<string, QuestionDto[]>();
  for (const question of questions) {
    const key = question.group ?? question.id;
    const group = groups.get(key);
    if (group == null) {
      groups.set(key, [question]);
    } else {
      group.push(question);
    }
  }
  return [...groups.values()];
}
