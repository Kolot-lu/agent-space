import { View, cleanup, effect, signal } from "nsh";
import { RichEditor } from "nsh/base";
import { type ComposerAttachmentChip } from "./attachment-chip";
import { AttachmentChipRow } from "./attachment-chip-row";
import { bindComposerKeys } from "./composer-bindings";
import { COMPOSER_EDITOR_CLASSES, COMPOSER_EDITOR_STYLES } from "./classes";
import { ComposerChrome, ComposerFooter } from "./composer-chrome";
import { pasteComposerClipboard } from "./composer-paste";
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

/** Imperative helpers for harness tests (same path as clipboard paste). */
export type ComposerHandle = {
  readonly pasteSmart: (text: string) => boolean;
  readonly pasteMedia: () => Promise<boolean>;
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
  /** Pending attachment chips shown above the editor. */
  readonly attachments?: readonly ComposerAttachmentChip[];
  readonly onRemoveAttachment?: (id: string) => void;
  /** Paperclip: open the native file picker. Hidden when omitted. */
  readonly onAttach?: () => void;
  /** Pasted screenshot bytes. Return true when the paste was consumed. */
  readonly onPasteImage?: (
    bytes: Uint8Array,
    mime: string,
  ) => void | Promise<void>;
  /** Pasted or dropped file paths. Return true when the paste was consumed. */
  readonly onPasteFiles?: (paths: readonly string[]) => void | Promise<void>;
  /** Ready attachment ids exist, so Send may fire with empty text. */
  readonly canSendAttachments?: boolean;
};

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
  });
  const editor = session.editor;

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
      <View class="rounded-(--radius) border border-input bg-card overflow-hidden focus-within:outline-2 focus-within:outline-ring">
        <AttachmentChipRow
          testID={testID()}
          chips={chips()}
          onRemove={props.onRemoveAttachment}
        />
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
          onAttach={props.onAttach}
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
