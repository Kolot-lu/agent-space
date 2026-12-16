import { expect, test } from "nsh/test";
import {
  createComposerEditor,
  type ComposerEditorHandlers,
} from "./editor";

function idleHandlers(
  overrides: Partial<ComposerEditorHandlers> = {},
): ComposerEditorHandlers {
  return {
    send: () => undefined,
    stop: () => undefined,
    onCodePaste: () => undefined,
    onLongPaste: () => undefined,
    ...overrides,
  };
}

test("composer editor Markdown round-trip keeps marks and fences", () => {
  const session = createComposerEditor("", idleHandlers());
  try {
    const source =
      "Please fix **bold** and `code`.\n\n- item\n\n```\nconst x = 1;\n```";
    session.editor.setContent(source, "markdown");
    const out = session.editor.getMarkdown();
    expect(out).toContain("**bold**");
    expect(out).toContain("`code`");
    expect(out).toContain("const x = 1");
  } finally {
    session.dispose();
  }
});

test("composer editor starts empty", () => {
  const session = createComposerEditor("", idleHandlers());
  try {
    expect(session.editor.isEmpty).toBe(true);
    expect(session.editor.getMarkdown().trim()).toBe("");
  } finally {
    session.dispose();
  }
});

test("pasteSmart inserts a fenced code block and reports the paste", () => {
  let coded: string | null = null;
  const session = createComposerEditor(
    "",
    idleHandlers({
      onCodePaste: (text) => {
        coded = text;
      },
    }),
  );
  try {
    const sample = "fn main() {\n  println!(\"hi\");\n}\n";
    expect(session.pasteSmart(sample)).toBe(true);
    expect(coded).toBe(sample);
    expect(session.editor.getMarkdown()).toContain("```");
    expect(session.editor.getMarkdown()).toContain("println");
  } finally {
    session.dispose();
  }
});

test("pasteSmart long paste leaves the editor empty and reports the chip", () => {
  let longText: string | null = null;
  const session = createComposerEditor(
    "",
    idleHandlers({
      onLongPaste: (text) => {
        longText = text;
      },
    }),
  );
  try {
    const lines = Array.from({ length: 80 }, (_, i) => `line ${i}`).join("\n");
    expect(session.pasteSmart(lines)).toBe(true);
    expect(longText).toBe(lines);
    expect(session.editor.isEmpty).toBe(true);
  } finally {
    session.dispose();
  }
});
