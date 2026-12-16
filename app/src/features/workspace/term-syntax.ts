import { token } from "nsh";
import type {
  TextViewBlock,
  TextViewDocument,
  TextViewInline,
  TextViewListItem,
} from "nsh/base";

/**
 * Allsum dark-panel syntax colours (same hex in light and dark theme
 * tokens). Used when the app appearance is light but the Feed sits on
 * always-dark `term-bg` — built-in TextView highlighting would pick the
 * light AdaptiveColor branch and wash out on the panel.
 */
export type TermSyntaxKind =
  | "comment"
  | "keyword"
  | "string"
  | "number"
  | "title"
  | "attr"
  | "built";

type HlTokenName =
  | "hl-comment"
  | "hl-keyword"
  | "hl-string"
  | "hl-number"
  | "hl-title"
  | "hl-attr"
  | "hl-built";

const SYNTAX_TOKEN: Record<TermSyntaxKind, HlTokenName> = {
  comment: "hl-comment",
  keyword: "hl-keyword",
  string: "hl-string",
  number: "hl-number",
  title: "hl-title",
  attr: "hl-attr",
  built: "hl-built",
};

/**
 * Annotate fenced code blocks with absolute `textStyle` colours so they
 * read on `term-bg` in light appearance. Leaves unnamed fences alone
 * (plain `term-fg`).
 */
export function annotateTermSyntax(document: TextViewDocument): TextViewDocument {
  return {
    ...document,
    blocks: document.blocks.map(annotateBlock),
    footnotes: document.footnotes?.map((footnote) => ({
      ...footnote,
      children: footnote.children.map(annotateBlock),
    })),
  };
}

function annotateBlock(block: TextViewBlock): TextViewBlock {
  switch (block.type) {
    case "codeBlock": {
      if (block.language == null || block.language === "") {
        return block;
      }
      return {
        ...block,
        content: highlightCodeInlines(block.code),
      };
    }
    case "blockquote":
    case "details":
      return { ...block, children: block.children.map(annotateBlock) };
    case "list":
      return {
        ...block,
        items: block.items.map(annotateListItem),
      };
    case "custom": {
      if (block.children == null) {
        return block;
      }
      return { ...block, children: block.children.map(annotateBlock) };
    }
    default:
      return block;
  }
}

function annotateListItem(item: TextViewListItem): TextViewListItem {
  return { ...item, children: item.children.map(annotateBlock) };
}

/**
 * Lightweight lexer good enough for Feed replies: comments, strings,
 * numbers, and common keywords / types. Spans must concatenate to `code`
 * exactly (TextView ignores annotated content otherwise).
 */
export function highlightCodeInlines(code: string): TextViewInline[] {
  const spans: TextViewInline[] = [];
  let i = 0;
  while (i < code.length) {
    const comment = matchLineComment(code, i) ?? matchBlockComment(code, i);
    if (comment != null) {
      spans.push(styled(comment.text, "comment"));
      i = comment.end;
      continue;
    }
    const stringLit = matchString(code, i);
    if (stringLit != null) {
      spans.push(styled(stringLit.text, "string"));
      i = stringLit.end;
      continue;
    }
    const numberLit = matchNumber(code, i);
    if (numberLit != null) {
      spans.push(styled(numberLit.text, "number"));
      i = numberLit.end;
      continue;
    }
    const word = matchWord(code, i);
    if (word != null) {
      const kind = wordKind(word.text);
      spans.push(kind != null ? styled(word.text, kind) : { type: "text", text: word.text });
      i = word.end;
      continue;
    }
    const next = nextPlainEnd(code, i);
    spans.push({ type: "text", text: code.slice(i, next) });
    i = next;
  }
  return mergeAdjacentText(spans);
}

function styled(text: string, kind: TermSyntaxKind): TextViewInline {
  return {
    type: "textStyle",
    color: token(SYNTAX_TOKEN[kind]),
    content: [{ type: "text", text }],
  };
}

type Match = { readonly text: string; readonly end: number };

function matchLineComment(code: string, i: number): Match | null {
  if (code.startsWith("//", i) || code.startsWith("#", i)) {
    const end = code.indexOf("\n", i);
    const stop = end === -1 ? code.length : end;
    return { text: code.slice(i, stop), end: stop };
  }
  return null;
}

function matchBlockComment(code: string, i: number): Match | null {
  if (!code.startsWith("/*", i)) {
    return null;
  }
  const close = code.indexOf("*/", i + 2);
  const end = close === -1 ? code.length : close + 2;
  return { text: code.slice(i, end), end };
}

function matchString(code: string, i: number): Match | null {
  const quote = code[i];
  if (quote !== '"' && quote !== "'" && quote !== "`") {
    return null;
  }
  let j = i + 1;
  while (j < code.length) {
    const ch = code[j];
    if (ch === "\\") {
      j += 2;
      continue;
    }
    if (ch === quote) {
      return { text: code.slice(i, j + 1), end: j + 1 };
    }
    j += 1;
  }
  return { text: code.slice(i), end: code.length };
}

function matchNumber(code: string, i: number): Match | null {
  if (!isDigit(code[i]) && !(code[i] === "." && isDigit(code[i + 1] ?? ""))) {
    return null;
  }
  let j = i;
  while (j < code.length && (isDigit(code[j]) || code[j] === "." || code[j] === "_")) {
    j += 1;
  }
  return { text: code.slice(i, j), end: j };
}

function matchWord(code: string, i: number): Match | null {
  if (!isIdentStart(code[i])) {
    return null;
  }
  let j = i + 1;
  while (j < code.length && isIdentCont(code[j])) {
    j += 1;
  }
  return { text: code.slice(i, j), end: j };
}

function nextPlainEnd(code: string, i: number): number {
  let j = i + 1;
  while (j < code.length) {
    if (
      code.startsWith("//", j) ||
      code.startsWith("/*", j) ||
      code[j] === "#" ||
      code[j] === '"' ||
      code[j] === "'" ||
      code[j] === "`" ||
      isDigit(code[j]) ||
      isIdentStart(code[j])
    ) {
      break;
    }
    j += 1;
  }
  return j;
}

function wordKind(word: string): TermSyntaxKind | null {
  if (KEYWORDS.has(word)) {
    return "keyword";
  }
  if (BUILTINS.has(word)) {
    return "built";
  }
  if (word[0] !== undefined && word[0] >= "A" && word[0] <= "Z") {
    return "title";
  }
  return null;
}

function mergeAdjacentText(spans: TextViewInline[]): TextViewInline[] {
  const out: TextViewInline[] = [];
  for (const span of spans) {
    const last = out[out.length - 1];
    if (
      span.type === "text" &&
      last != null &&
      last.type === "text"
    ) {
      out[out.length - 1] = { type: "text", text: last.text + span.text };
      continue;
    }
    out.push(span);
  }
  return out;
}

function isDigit(ch: string): boolean {
  return ch >= "0" && ch <= "9";
}

function isIdentStart(ch: string): boolean {
  return (
    (ch >= "a" && ch <= "z") ||
    (ch >= "A" && ch <= "Z") ||
    ch === "_" ||
    ch === "$"
  );
}

function isIdentCont(ch: string): boolean {
  return isIdentStart(ch) || isDigit(ch);
}

const KEYWORDS: ReadonlySet<string> = new Set([
  "as",
  "async",
  "await",
  "break",
  "case",
  "catch",
  "class",
  "const",
  "continue",
  "debugger",
  "default",
  "delete",
  "do",
  "else",
  "enum",
  "export",
  "extends",
  "false",
  "finally",
  "for",
  "from",
  "function",
  "if",
  "implements",
  "import",
  "in",
  "instanceof",
  "interface",
  "let",
  "new",
  "null",
  "of",
  "return",
  "static",
  "super",
  "switch",
  "this",
  "throw",
  "true",
  "try",
  "typeof",
  "undefined",
  "var",
  "void",
  "while",
  "with",
  "yield",
  "type",
  "namespace",
  "module",
  "declare",
  "readonly",
  "private",
  "public",
  "protected",
  "abstract",
  "fn",
  "mut",
  "pub",
  "struct",
  "impl",
  "trait",
  "use",
  "mod",
  "match",
  "loop",
  "move",
  "ref",
  "self",
  "Self",
  "crate",
  "super",
  "where",
  "async",
  "await",
  "dyn",
  "def",
  "elif",
  "except",
  "lambda",
  "pass",
  "raise",
  "with",
  "None",
  "True",
  "False",
  "and",
  "or",
  "not",
  "is",
]);

const BUILTINS: ReadonlySet<string> = new Set([
  "string",
  "number",
  "boolean",
  "any",
  "unknown",
  "never",
  "object",
  "symbol",
  "bigint",
  "Array",
  "Promise",
  "Record",
  "Map",
  "Set",
  "Error",
  "Date",
  "JSON",
  "Math",
  "console",
  "i32",
  "i64",
  "u32",
  "u64",
  "f32",
  "f64",
  "usize",
  "isize",
  "bool",
  "str",
  "String",
  "Vec",
  "Option",
  "Result",
  "int",
  "float",
  "str",
  "list",
  "dict",
  "tuple",
]);
