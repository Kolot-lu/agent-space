import { signal } from "nsh";
import type { IdentityFieldMarks } from "./identity-diff";
import type { EditorSignal } from "./identity-editor-signals";

/** Empty error / mark signals used by identity editor unit tests. */
export function identityTestSignals(): {
  readonly nameError: EditorSignal<string | null>;
  readonly descError: EditorSignal<string | null>;
  readonly iconError: EditorSignal<string | null>;
  readonly switchError: EditorSignal<string | null>;
  readonly marks: EditorSignal<IdentityFieldMarks | null>;
  readonly restored: EditorSignal<boolean>;
} {
  return {
    nameError: signal<string | null>(null) as EditorSignal<string | null>,
    descError: signal<string | null>(null) as EditorSignal<string | null>,
    iconError: signal<string | null>(null) as EditorSignal<string | null>,
    switchError: signal<string | null>(null) as EditorSignal<string | null>,
    marks: signal<IdentityFieldMarks | null>(
      null,
    ) as EditorSignal<IdentityFieldMarks | null>,
    restored: signal(false) as EditorSignal<boolean>,
  };
}
