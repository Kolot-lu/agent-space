import type { TextViewInline } from "nsh/base";
import { styled } from "./kinds";
import { wordKind } from "./words";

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
