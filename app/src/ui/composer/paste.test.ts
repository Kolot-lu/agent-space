import { expect, test } from "nsh/test";
import {
  CODE_PASTE_MIN_LINES,
  LONG_PASTE_MIN_CHARS,
  LONG_PASTE_MIN_LINES,
  classifyPaste,
  countLines,
  fenceMarkdown,
} from "./paste";

const CASES: ReadonlyArray<{
  readonly name: string;
  readonly text: string;
  readonly kind: "plain" | "code" | "long";
}> = [
  {
    name: "short prose",
    text: "Please fix the checkout total.",
    kind: "plain",
  },
  {
    name: "two lines stay plain",
    text: "line one\nline two",
    kind: "plain",
  },
  {
    name: "indented multi-line becomes code",
    text: "fn main() {\n  println!(\"hi\");\n  Ok(())\n}\n",
    kind: "code",
  },
  {
    name: "symbol-heavy lines become code",
    text: "const x = 1;\nconst y = x => x + 1;\nreturn y(x);\n",
    kind: "code",
  },
  {
    name: "stack trace becomes code",
    text: "Error: boom\n    at Object.<anonymous> (total.test.ts:41:23)\n    at Runtime._execModule\n",
    kind: "code",
  },
  {
    name: "long by line count",
    text: Array.from({ length: LONG_PASTE_MIN_LINES }, (_, i) => `line ${i}`).join(
      "\n",
    ),
    kind: "long",
  },
  {
    name: "long by character count",
    text: "x".repeat(LONG_PASTE_MIN_CHARS),
    kind: "long",
  },
];

for (const row of CASES) {
  test(`classifyPaste: ${row.name}`, () => {
    expect(classifyPaste(row.text)).toBe(row.kind);
  });
}

test("countLines ignores a trailing newline", () => {
  expect(countLines("a\nb\n")).toBe(2);
  expect(countLines("a\nb")).toBe(2);
  expect(countLines("")).toBe(0);
});

test("fenceMarkdown grows the fence when the body contains backticks", () => {
  expect(fenceMarkdown("ok")).toBe("```\nok\n```");
  expect(fenceMarkdown("has ``` inside", "log")).toBe(
    "````log\nhas ``` inside\n````",
  );
});

test("CODE_PASTE_MIN_LINES is at least 3", () => {
  expect(CODE_PASTE_MIN_LINES).toBeGreaterThanOrEqual(3);
});
