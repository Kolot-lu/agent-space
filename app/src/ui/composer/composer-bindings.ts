import { effect, keymap } from "nsh";

/**
 * Window-level Escape→Stop and media-aware paste while the composer is focused.
 */
export function bindComposerKeys(options: {
  readonly focused: () => boolean;
  readonly showStop: () => boolean;
  readonly onStop: () => void;
  readonly pasteEnabled: () => boolean;
  readonly onPaste: () => void;
}): void {
  effect(() => {
    if (!options.showStop() || !options.focused()) {
      return;
    }
    return keymap.bind("escape", options.onStop, {
      when: "always",
      overFocused: true,
    });
  });

  effect(() => {
    if (!options.focused() || !options.pasteEnabled()) {
      return;
    }
    return keymap.bind("mod+v", options.onPaste, {
      when: "always",
      overFocused: true,
    });
  });
}
