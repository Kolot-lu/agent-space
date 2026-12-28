import { signal } from "nsh";
import type { QuestionId } from "../../generated";

function createDraft() {
  return {
    text: signal(""),
    chosen: signal<readonly number[]>([]),
    saveAsRule: signal(false),
  };
}

export type QuestionDraft = ReturnType<typeof createDraft>;

/** Half-written answers by question: they outlive the dialog that shows them. */
const drafts = new Map<QuestionId, QuestionDraft>();

export function draftOf(id: QuestionId): QuestionDraft {
  let draft = drafts.get(id);
  if (draft == null) {
    draft = createDraft();
    drafts.set(id, draft);
  }
  return draft;
}

/** For a question that is answered or closed: nothing is left to write. */
export function dropDraft(id: QuestionId): void {
  drafts.delete(id);
}

export function hasAnswer(draft: QuestionDraft): boolean {
  return draft.text().trim() !== "" || draft.chosen().length > 0;
}
