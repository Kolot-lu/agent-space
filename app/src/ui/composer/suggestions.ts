import { signal } from "nsh";
import {
  replaceSuggestion,
  setSuggestionOpen,
  suggestion,
  type RichEditorSession,
  type RichNodeJSON,
  type RichPluginSpec,
} from "nsh/base";
import {
  commandItems,
  mentionAgentItems,
  rankByQuery,
  type SuggestionItem,
  type SuggestionSources,
} from "./suggestion-items";

export type SuggestionKind = "mention" | "command";

/** What the popup shows while a trigger (`@` or `/`) is active. */
export type SuggestionView = {
  readonly kind: SuggestionKind;
  readonly query: string;
  readonly items: readonly SuggestionItem[];
  readonly selected: number;
  readonly loading: boolean;
};

const MENTION_KEY = "mention";
const SLASH_KEY = "slash";
const CAPTURE = ["ArrowUp", "ArrowDown", "Enter", "Tab"];
const TRIGGERS: readonly { key: string; kind: SuggestionKind; char: string }[] = [
  { key: MENTION_KEY, kind: "mention", char: "@" },
  { key: SLASH_KEY, kind: "command", char: "/" },
];

/** Characters Markdown would escape (`my_file` → `my\_file`), which agents must not receive. */
const MARKDOWN_SPECIAL = /[\\`*_[\]<>#|~]/;

/**
 * What a pick writes: plain text, or an inline-code span when the text holds characters
 * Markdown escapes, so a path reaches the agent exactly as written.
 */
export function insertionOf(text: string): string | RichNodeJSON[] {
  if (!MARKDOWN_SPECIAL.test(text)) {
    return `${text} `;
  }
  return [
    { type: "text", text, marks: [{ type: "code" }] },
    { type: "text", text: " " },
  ];
}

export type ComposerSuggestions = {
  /** Plugins to hand to the editor session (they must come first). */
  readonly plugins: readonly RichPluginSpec[];
  /** Follows the session; call once after it exists. */
  readonly attach: (editor: RichEditorSession) => void;
  readonly view: () => SuggestionView | null;
  readonly pick: (index: number) => void;
  readonly highlight: (index: number) => void;
};

/**
 * `@` (agents and repository files) and `/` (skills) suggestions over RichEditor's
 * suggestion plugin. The editor owns the trigger and query; this keeps the list,
 * the highlighted row and what a pick inserts.
 */
export function createComposerSuggestions(
  sources: () => SuggestionSources | undefined,
): ComposerSuggestions {
  const view = signal<SuggestionView | null>(null);
  let editor: RichEditorSession | null = null;
  let seenKeys = 0;
  let fileRequest = 0;
  let activeKey = "";

  const plugins = TRIGGERS.map(({ key, char }) =>
    suggestion({
      key,
      char,
      startOfLine: char === "/",
      decorationClass: "text-primary font-medium",
      captureKeys: CAPTURE,
    }),
  );

  function publish(next: SuggestionView): void {
    view.set(next);
  }

  function setOpen(key: string, open: boolean): void {
    editor?.run(setSuggestionOpen(open, key));
  }

  function begin(kind: SuggestionKind, key: string, query: string, keyCount: number): void {
    activeKey = key;
    seenKeys = keyCount;
    fileRequest += 1;
    const src = sources();
    const items =
      kind === "mention"
        ? rankByQuery(mentionAgentItems(src?.agents?.() ?? []), query, 6)
        : rankByQuery(commandItems(src?.commands?.() ?? []), query, 8);
    const wantsFiles = kind === "mention" && src?.searchFiles != null;
    publish({ kind, query, items, selected: 0, loading: wantsFiles });
    setOpen(key, items.length > 0 || wantsFiles);
    if (wantsFiles) {
      void loadFiles(key, query, items, src?.searchFiles);
    }
  }

  async function loadFiles(
    key: string,
    query: string,
    agents: readonly SuggestionItem[],
    search: SuggestionSources["searchFiles"],
  ): Promise<void> {
    const mine = fileRequest;
    let paths: readonly string[] = [];
    try {
      paths = (await search?.(query)) ?? [];
    } catch {
      paths = [];
    }
    const current = view();
    if (mine !== fileRequest || current == null || activeKey !== key) {
      return;
    }
    const files: SuggestionItem[] = paths.map((path) => ({
      id: `file:${path}`,
      kind: "file",
      label: path,
    }));
    const items = [...agents, ...files];
    publish({ ...current, items, loading: false, selected: 0 });
    setOpen(key, items.length > 0);
  }

  function pick(index: number): void {
    const current = view();
    const item = current?.items[index];
    if (editor == null || current == null || item == null) {
      return;
    }
    const trigger = current.kind === "mention" ? "@" : "/";
    editor.run(replaceSuggestion(insertionOf(`${trigger}${item.label}`), activeKey));
    editor.focus();
  }

  function move(delta: number): void {
    const current = view();
    if (current == null || current.items.length === 0) {
      return;
    }
    const count = current.items.length;
    publish({ ...current, selected: (current.selected + delta + count) % count });
  }

  function refresh(): void {
    if (editor == null) {
      return;
    }
    for (const { key, kind } of TRIGGERS) {
      const state = editor.suggestion(key);
      if (state?.active !== true) {
        continue;
      }
      const query = state.query ?? "";
      const current = view();
      if (current == null || current.kind !== kind || current.query !== query) {
        begin(kind, key, query, state.keyCount);
        return;
      }
      if (state.keyCount !== seenKeys) {
        seenKeys = state.keyCount;
        applyKey(state.lastKey ?? "");
      }
      return;
    }
    if (view() != null) {
      fileRequest += 1;
      view.set(null);
    }
  }

  function applyKey(lastKey: string): void {
    if (lastKey === "ArrowDown") {
      move(1);
    } else if (lastKey === "ArrowUp") {
      move(-1);
    } else if (lastKey === "Enter" || lastKey === "Tab") {
      pick(view()?.selected ?? 0);
    }
  }

  return {
    plugins,
    attach: (session) => {
      editor = session;
      session.on("transaction", refresh);
    },
    view,
    pick,
    highlight: (index) => {
      const current = view();
      if (current != null && current.selected !== index) {
        publish({ ...current, selected: index });
      }
    },
  };
}
