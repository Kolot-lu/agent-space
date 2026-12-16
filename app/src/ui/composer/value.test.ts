import { expect, test } from "nsh/test";
import { composeComposerMarkdown, type LongPasteChip } from "./value";

test("composeComposerMarkdown joins editor body with long-paste fences", () => {
  const pastes: LongPasteChip[] = [
    { id: "1", text: "a\nb", lineCount: 2, open: false },
  ];
  expect(composeComposerMarkdown("hello", pastes)).toBe(
    "hello\n\n```\na\nb\n```",
  );
  expect(composeComposerMarkdown("", pastes)).toBe("```\na\nb\n```");
  expect(composeComposerMarkdown("hello", [])).toBe("hello");
  expect(composeComposerMarkdown("", [])).toBe("");
});
