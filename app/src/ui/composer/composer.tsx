import { View, cleanup, effect, keymap, signal } from "nsh";
import { RichEditor } from "nsh/base";
import { COMPOSER_EDITOR_CLASSES, COMPOSER_EDITOR_STYLES } from "./classes";
import { ComposerChrome, ComposerFooter } from "./composer-chrome";
import {
  createComposerEditor,
  pasteCodeAsPlainText,
  type ComposerEditor,
} from "./editor";
import { countLines } from "./paste";
import {
  composeComposerMarkdown,
  type LongPasteChip,
} from "./value";

const DEFAULT_MAX_INPUT_HEIGHT = 280;

/** Imperative helpers for harness tests (same path as clipboard smart paste). */
export type ComposerHandle = {
  readonly pasteSmart: (text: string) => boolean;
};

export type ComposerProps = {
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly onSend: () => void;
  readonly placeholder?: string;
  readonly accessibilityLabel?: string;
  readonly disabled?: boolean;
  readonly sending?: boolean;
  /** Agent / coordinator is working; Stop replaces Send when `onStop` is set. */
  readonly working?: boolean;
  /** Interrupt the in-flight turn (wired to pause/cancel by the screen). */
  readonly onStop?: () => void;
  /** Name used in working copy and Stop’s accessibility label (e.g. agent name). */
  readonly targetName?: string;
  /** Called once with paste helpers (headless paste may skip RichEditor hooks). */
  readonly onReady?: (handle: ComposerHandle) => void;
  readonly testID?: string;
  readonly sendTestID?: string;
  readonly stopTestID?: string;
  /** Cap for the growing field (~40% of a typical pane). */
  readonly maxHeight?: number;
};

/**
 * Shared Feed / agent chat composer: Markdown while typing, Enter sends,
 * smart paste, Stop while working. Value in/out is a Markdown string.
 */
export function Composer(props: ComposerProps) {
  const testID = () => props.testID ?? "composer";
  const sendTestID = () => props.sendTestID ?? `${testID()}-send`;
  const stopTestID = () => props.stopTestID ?? `${testID()}-stop`;
  const maxHeight = () => props.maxHeight ?? DEFAULT_MAX_INPUT_HEIGHT;
  const targetName = () => props.targetName ?? "agent";
  const revision = signal(0);
  const codePastePlain = signal<string | null>(null);
  const longPastes = signal<LongPasteChip[]>([]);
  const lastEmitted = signal(props.value);
  const focused = signal(false);
  let applyingExternal = false;
  /** Skip the next props→editor sync; it is our own onChange echo. */
  let skipNextSync = false;
  let pasteSeq = 0;

  const session: ComposerEditor = createComposerEditor(props.value, {
    send: () => trySend(),
    // Esc is captured on the editor (focus-only); only acts while Stop is shown.
    stop: () => {
      if (showStop()) {
        props.onStop?.();
      }
    },
    onCodePaste: (text) => {
      codePastePlain.set(text);
    },
    onLongPaste: (text) => {
      pasteSeq += 1;
      const chip: LongPasteChip = {
        id: `long-${pasteSeq}`,
        text,
        lineCount: countLines(text),
        open: false,
      };
      longPastes.set([...longPastes(), chip]);
      if (!editor.isEmpty) {
        applyingExternal = true;
        editor.setContent("", "markdown");
        applyingExternal = false;
      }
      emitFromEditor();
    },
  });
  const editor = session.editor;
  props.onReady?.({ pasteSmart: (text) => session.pasteSmart(text) });

  cleanup(() => {
    session.dispose();
  });

  editor.on("revision", () => {
    revision.set(editor.revision);
    if (!applyingExternal) {
      emitFromEditor();
    }
  });

  effect(() => {
    const incoming = props.value;
    if (skipNextSync) {
      skipNextSync = false;
      lastEmitted.set(incoming);
      return;
    }
    if (incoming === lastEmitted()) {
      return;
    }
    const explained = composeComposerMarkdown(
      editor.getMarkdown(),
      longPastes(),
    );
    if (incoming === explained) {
      lastEmitted.set(incoming);
      return;
    }
    applyingExternal = true;
    if (incoming.trim() === "") {
      codePastePlain.set(null);
      longPastes.set([]);
    }
    editor.setContent(incoming, "markdown");
    lastEmitted.set(incoming);
    applyingExternal = false;
    revision.set(editor.revision);
  });

  // Escape→Stop only while working (plugin captures when the editor has focus).
  effect(() => {
    session.setEscapeCapturing(showStop());
  });

  // Window-level Esc while the composer reports focus; overFocused so RichEditor
  // does not swallow it if captureKeys is late or focus tracking differs.
  effect(() => {
    if (!showStop() || !focused()) {
      return;
    }
    return keymap.bind(
      "escape",
      () => {
        props.onStop?.();
      },
      { when: "always", overFocused: true },
    );
  });

  function currentMarkdown(): string {
    revision();
    longPastes();
    return composeComposerMarkdown(editor.getMarkdown(), longPastes());
  }

  function emitFromEditor(): void {
    const md = composeComposerMarkdown(editor.getMarkdown(), longPastes());
    if (md === lastEmitted()) {
      return;
    }
    skipNextSync = true;
    lastEmitted.set(md);
    props.onChange(md);
  }

  function canSend(): boolean {
    return (
      currentMarkdown().trim() !== "" &&
      props.disabled !== true &&
      props.working !== true
    );
  }

  function showStop(): boolean {
    return props.working === true && props.onStop != null;
  }

  function trySend(): void {
    if (!canSend()) {
      return;
    }
    props.onSend();
  }

  function undoCodePaste(): void {
    const plain = codePastePlain();
    if (plain == null) {
      return;
    }
    pasteCodeAsPlainText(editor, plain);
    codePastePlain.set(null);
  }

  function toggleLongPaste(id: string): void {
    longPastes.set(
      longPastes().map((paste) =>
        paste.id === id ? { ...paste, open: !paste.open } : paste,
      ),
    );
  }

  function removeLongPaste(id: string): void {
    longPastes.set(longPastes().filter((paste) => paste.id !== id));
    emitFromEditor();
  }

  function editorPlaceholder(): string {
    if (showStop()) {
      // No auto-send queue: draft stays until the user Sends after Stop / idle.
      return `You can keep typing. Press Stop to interrupt ${targetName()}, then Send when ready.`;
    }
    return props.placeholder ?? `Message ${targetName()}…`;
  }

  const sendEnabled = () => canSend() && props.sending !== true;

  return (
    <View class="gap-1.5 flex-none">
      <View class="rounded-(--radius) border border-input bg-card overflow-hidden focus-within:outline-2 focus-within:outline-ring">
        <RichEditor
          testID={testID()}
          editor={editor}
          placeholder={editorPlaceholder()}
          accessibilityLabel={props.accessibilityLabel}
          editable={props.disabled !== true}
          autoCorrect={false}
          classes={COMPOSER_EDITOR_CLASSES}
          styles={COMPOSER_EDITOR_STYLES}
          onFocus={() => focused.set(true)}
          onBlur={() => focused.set(false)}
          style={{
            minHeight: 40,
            maxHeight: maxHeight(),
          }}
          class="min-w-0 w-full"
        />
        <ComposerChrome
          testID={testID()}
          sendTestID={sendTestID()}
          stopTestID={stopTestID()}
          targetName={targetName()}
          showStop={showStop()}
          sendEnabled={sendEnabled()}
          sending={props.sending === true}
          longPastes={longPastes()}
          codePastePlain={codePastePlain()}
          onToggleLongPaste={toggleLongPaste}
          onRemoveLongPaste={removeLongPaste}
          onStop={() => props.onStop?.()}
          onSend={trySend}
          onUndoCodePaste={undoCodePaste}
        />
      </View>
      <ComposerFooter
        testID={testID()}
        targetName={targetName()}
        showStop={showStop()}
        codePastePlain={codePastePlain()}
        onUndoCodePaste={undoCodePaste}
      />
    </View>
  );
}
