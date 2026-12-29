import { View, cleanup, computed, effect, linkedSignal, signal, untracked } from "nsh";
import { AttachmentChipRow } from "./attachment-chip-row";
import { bindComposerKeys } from "./composer-bindings";
import { ComposerEditorView } from "./composer-editor-view";
import type { ComposerProps } from "./composer-props";
import { ComposerChrome, ComposerFooter } from "./composer-chrome";
import { pasteComposerClipboard } from "./composer-paste";
import {
  createComposerEditor,
  pasteCodeAsPlainText,
  type ComposerEditor,
} from "./editor";
import { countLines } from "./paste";
import { SuggestionPopup } from "./suggestion-popup";
import { createComposerSuggestions } from "./suggestions";
import {
  composeComposerMarkdown,
  type LongPasteChip,
} from "./value";

const DEFAULT_MAX_INPUT_HEIGHT = 280;

export type { ComposerHandle, ComposerProps } from "./composer-props";

/** Shared Feed / agent chat composer. */
export function Composer(props: ComposerProps) {
  const testID = () => props.testID ?? "composer";
  const sendTestID = () => props.sendTestID ?? `${testID()}-send`;
  const stopTestID = () => props.stopTestID ?? `${testID()}-stop`;
  const maxHeight = () => props.maxHeight ?? DEFAULT_MAX_INPUT_HEIGHT;
  const targetName = () => props.targetName ?? "agent";
  const revision = signal(0);
  /** Bumps each time the value turns blank (sent or cleared); paste chips and undo reset then. */
  const blanked = computed<{ blank: boolean; count: number }>((prev) => {
    const blank = props.value.trim() === "";
    if (prev == null) {
      return { blank, count: 0 };
    }
    if (blank === prev.blank) {
      return prev;
    }
    return { blank, count: blank ? prev.count + 1 : prev.count };
  });
  const clears = computed(() => blanked().count);
  const codePastePlain = linkedSignal<string | null>(() => {
    clears();
    return null;
  });
  const longPastes = linkedSignal<LongPasteChip[]>(() => {
    clears();
    return [];
  });
  /** Markdown last sent through `onChange` or applied from `props.value` (not reactive). */
  let lastEmitted = props.value;
  const focused = signal(false);
  let applyingExternal = false;
  /** Skip the next props→editor sync; it is our own onChange echo. */
  let skipNextSync = false;
  let pasteSeq = 0;

  const suggest = createComposerSuggestions(() => props.suggestions);
  const session: ComposerEditor = createComposerEditor(props.value, {
    send: () => trySend(),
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
  }, suggest.plugins);
  const editor = session.editor;
  suggest.attach(editor);

  async function pasteMedia(): Promise<boolean> {
    return pasteComposerClipboard(session, {
      onPasteImage: props.onPasteImage,
      onPasteFiles: props.onPasteFiles,
    });
  }

  props.onReady?.({
    pasteSmart: (text) => session.pasteSmart(text),
    pasteMedia,
  });

  cleanup(() => {
    session.dispose();
  });

  editor.on("revision", () => {
    revision.set(editor.revision);
    if (!applyingExternal) {
      emitFromEditor();
    }
  });

  // Pushes an outside value into the editor. Writes no signals: chips and the code-paste undo
  // reset through `clears`, and the editor's own "revision" event updates `revision`.
  effect(() => {
    const incoming = props.value;
    if (skipNextSync) {
      skipNextSync = false;
      lastEmitted = incoming;
      return;
    }
    if (incoming === lastEmitted) {
      return;
    }
    lastEmitted = incoming;
    const explained = untracked(() =>
      composeComposerMarkdown(editor.getMarkdown(), longPastes()),
    );
    if (incoming === explained) {
      return;
    }
    applyingExternal = true;
    editor.setContent(incoming, "markdown");
    applyingExternal = false;
  });

  effect(() => {
    session.setEscapeCapturing(showStop());
  });

  bindComposerKeys({
    focused,
    showStop,
    onStop: () => props.onStop?.(),
    pasteEnabled: () =>
      props.onPasteImage != null || props.onPasteFiles != null,
    onPaste: () => {
      void pasteMedia();
    },
  });

  function currentMarkdown(): string {
    revision();
    longPastes();
    return composeComposerMarkdown(editor.getMarkdown(), longPastes());
  }

  function emitFromEditor(): void {
    const md = composeComposerMarkdown(editor.getMarkdown(), longPastes());
    if (md === lastEmitted) {
      return;
    }
    skipNextSync = true;
    lastEmitted = md;
    props.onChange(md);
  }

  function canSend(): boolean {
    const hasText = currentMarkdown().trim() !== "";
    const hasFiles = props.canSendAttachments === true;
    return (
      (hasText || hasFiles) &&
      props.disabled !== true &&
      props.sending !== true &&
      props.sendBlocked == null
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
      return `Message ${targetName()} while it works: it gets the message now or when the turn ends.`;
    }
    return props.placeholder ?? `Message ${targetName()}…`;
  }

  const sendEnabled = () => canSend();
  const chips = () => props.attachments ?? [];

  return (
    <View class="gap-1.5 flex-none">
      <SuggestionPopup
        testID={testID()}
        view={suggest.view()}
        onPick={suggest.pick}
        onHighlight={suggest.highlight}
      />
      <View class="rounded-(--radius) border border-input bg-card overflow-hidden focus-within:outline-2 focus-within:outline-ring">
        <AttachmentChipRow
          testID={testID()}
          chips={chips()}
          onRemove={props.onRemoveAttachment}
        />
        <ComposerEditorView
          testID={testID()}
          editor={editor}
          placeholder={editorPlaceholder()}
          accessibilityLabel={props.accessibilityLabel}
          editable={props.disabled !== true}
          maxHeight={maxHeight()}
          onFocus={() => focused.set(true)}
          onBlur={() => focused.set(false)}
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
          onAttach={props.onAttach}
          toolbar={props.toolbar}
        />
      </View>
      <ComposerFooter
        testID={testID()}
        targetName={targetName()}
        showStop={showStop()}
        notice={props.notice ?? null}
        codePastePlain={codePastePlain()}
        onUndoCodePaste={undoCodePaste}
      />
    </View>
  );
}
