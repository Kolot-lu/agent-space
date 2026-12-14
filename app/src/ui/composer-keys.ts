/**
 * Keyboard event shape for {@link composerKeyAction} (unit-testable, no nsh).
 */
export type ComposerKeyEvent = {
  readonly key: string;
  readonly shiftKey: boolean;
  readonly composing: boolean;
};

export type ComposerKeyAction = "send" | "newline" | "none";

/**
 * Enter sends, Shift+Enter inserts a line, IME composition does nothing.
 */
export function composerKeyAction(event: ComposerKeyEvent): ComposerKeyAction {
  if (event.composing) {
    return "none";
  }
  if (event.key !== "Enter") {
    return "none";
  }
  if (event.shiftKey) {
    return "newline";
  }
  return "send";
}
