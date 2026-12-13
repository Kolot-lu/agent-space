import type { MessageKind } from "../../generated";

/**
 * Display label for every {@link MessageKind}. A `Record` over the union so a new
 * kind fails to compile until it gets a label here.
 */
const LABELS: Readonly<Record<MessageKind, string>> = {
  question: "Question",
  answer: "Answer",
  handoff: "Handoff",
  contract_changed: "Contract changed",
  note: "Note",
};

const ORDER: readonly MessageKind[] = [
  "question",
  "answer",
  "handoff",
  "contract_changed",
  "note",
];

/** Ordered kinds for filters and tests. */
export const MESSAGE_KINDS: readonly MessageKind[] = ORDER;

/** Label for a {@link MessageKind}. */
export function messageKindLabel(kind: MessageKind): string {
  return LABELS[kind];
}
