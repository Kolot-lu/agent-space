/**
 * Keyboard event shape for {@link composerKeyAction} (unit-testable, no nsh).
 */
export type ComposerKeyEvent = {
  readonly key: string;
  readonly shiftKey: boolean;
  /** Cmd on Apple platforms, Ctrl elsewhere (`Mod-Enter`). */
  readonly modKey?: boolean;
  readonly composing: boolean;
  /** True when the caret is inside a fenced / code-block node. */
  readonly inCodeBlock?: boolean;
};

export type ComposerKeyAction = "send" | "newline" | "none";

/**
 * Enter sends, Shift+Enter inserts a line, Mod+Enter sends from anywhere,
 * Enter inside a code block inserts a line, IME composition does nothing.
 */
export function composerKeyAction(event: ComposerKeyEvent): ComposerKeyAction {
  if (event.composing) {
    return "none";
  }
  if (event.key !== "Enter") {
    return "none";
  }
  if (event.modKey === true) {
    return "send";
  }
  if (event.shiftKey || event.inCodeBlock === true) {
    return "newline";
  }
  return "send";
}
