import {
  RichEditorPlugin,
  baseKeymap,
  command,
  createRichEditor,
  history,
  inputRules,
  markdown,
  markdownRules,
  starterKeymap,
  undo,
  type RichEditorSession,
  type RichPluginSpec,
} from "nsh/base";
import { composerKeyAction } from "../composer-keys";
import { classifyPaste, fenceMarkdown } from "./paste";

export type ComposerEditorHandlers = {
  /** Called when Enter / Mod+Enter should send. */
  send: () => void;
  /** Escape while the editor is focused and working — interrupt the turn. */
  stop: () => void;
  /** Smart code/log paste; show the “Paste as plain text” affordance. */
  onCodePaste: (text: string) => void;
  /** Long paste → collapsible chip (not inserted as raw lines). */
  onLongPaste: (text: string) => void;
};

export type ComposerEditor = {
  readonly editor: RichEditorSession;
  readonly handlers: ComposerEditorHandlers;
  /** Applies the same smart-paste path as the clipboard hook (for tests). */
  pasteSmart: (text: string) => boolean;
  /** Enable Escape→Stop capture only while working (editor-focused). */
  setEscapeCapturing: (enabled: boolean) => void;
  dispose: () => void;
};

/**
 * RichEditor session for the chat composer: Markdown in/out, Enter policy,
 * and smart paste hooks. Handlers are mutable so the view can refresh them
 * without recreating the session.
 */
export function createComposerEditor(
  initialMarkdown: string,
  handlers: ComposerEditorHandlers,
  leadingPlugins: readonly RichPluginSpec[] = [],
): ComposerEditor {
  let editor!: RichEditorSession;

  const keysPlugin = new RichEditorPlugin("composer-keys")
    .captureKeys(["Enter", "Shift-Enter", "Mod-Enter"], (key) => {
      const action = composerKeyAction({
        key: "Enter",
        shiftKey: key === "Shift-Enter",
        modKey: key === "Mod-Enter",
        composing: editor.composing,
        inCodeBlock: editor.isActive("codeBlock"),
      });
      if (action === "send") {
        handlers.send();
        return;
      }
      if (action === "newline") {
        insertNewline(editor);
      }
    });
  keysPlugin.capturing = true;

  // Separate plugin so Escape is only consumed while working.
  const escapePlugin = new RichEditorPlugin("composer-escape").captureKeys(
    ["Escape"],
    () => {
      handlers.stop();
    },
  );
  escapePlugin.capturing = false;

  function pasteSmart(text: string): boolean {
    if (text === "") {
      return false;
    }
    const kind = classifyPaste(text);
    if (kind === "plain") {
      editor.pasteText(text);
      return false;
    }
    if (kind === "long") {
      handlers.onLongPaste(text);
      return true;
    }
    editor.insertContent(fenceMarkdown(text), "markdown");
    handlers.onCodePaste(text);
    return true;
  }

  const pastePlugin = new RichEditorPlugin("composer-paste").handlePaste(
    (_slice, clipboard) => {
      const text = clipboard.text ?? "";
      if (text === "" || classifyPaste(text) === "plain") {
        return false;
      }
      return pasteSmart(text);
    },
  );

  editor = createRichEditor({
    content: initialMarkdown,
    format: "markdown",
    plugins: [
      ...leadingPlugins,
      history(),
      keysPlugin,
      escapePlugin,
      pastePlugin,
      starterKeymap(),
      baseKeymap(),
      inputRules(markdownRules()),
      markdown({ paste: false }),
    ],
  });

  return {
    editor,
    handlers,
    pasteSmart,
    setEscapeCapturing: (enabled) => {
      escapePlugin.capturing = enabled;
    },
    dispose: () => {
      editor.dispose();
    },
  };
}

/**
 * Undoes the last code-paste insertion and re-inserts the text as paragraphs.
 */
export function pasteCodeAsPlainText(
  editor: RichEditorSession,
  plain: string,
): void {
  editor.run(undo());
  editor.pasteText(plain);
}

function insertNewline(editor: RichEditorSession): void {
  if (editor.isActive("codeBlock")) {
    if (!editor.run(command("newlineInCode"))) {
      editor.insertContent("\n", "text");
    }
    return;
  }
  if (!editor.run(command("splitBlock"))) {
    editor.run(command("setHardBreak"));
  }
}
