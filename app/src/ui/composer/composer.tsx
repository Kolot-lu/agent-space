import { View, cleanup, effect, signal } from "nsh";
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
  const codePastePlain = signal<string | null>(null);
  const longPastes = signal<LongPasteChip[]>([]);
  const lastEmitted = signal(props.value);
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
    if (md === lastEmitted()) {
      return;
    }
    skipNextSync = true;
    lastEmitted.set(md);
    props.onChange(md);
  }

  function canSend(): boolean {
    const hasText = currentMarkdown().trim() !== "";
    const hasFiles = props.canSendAttachments === true;
    return (
      (hasText || hasFiles) &&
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
      return `You can keep typing. Press Stop to interrupt ${targetName()}, then Send when ready.`;
    }
    return props.placeholder ?? `Message ${targetName()}…`;
  }

  const sendEnabled = () => canSend() && props.sending !== true;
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
        codePastePlain={codePastePlain()}
        onUndoCodePaste={undoCodePaste}
      />
    </View>
  );
}
