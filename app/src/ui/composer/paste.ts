/** Lines at or above this become a long-paste chip (with char threshold). */
export const LONG_PASTE_MIN_LINES = 80;
/** Characters at or above this become a long-paste chip (with line threshold). */
export const LONG_PASTE_MIN_CHARS = 4_000;
/** Minimum lines before the code/log heuristic may fire. */
export const CODE_PASTE_MIN_LINES = 3;

export type PasteKind = "plain" | "code" | "long";

const STACK_TRACE =
  /(?:^|\n)(?:\s*at\s+\S|\s*Error:|\s*Exception\b|Traceback \(most recent call last\)|Caused by:)/;

const SYMBOL_HEAVY = /[{}();=<>/\\|&]|::|->|=>/;

/**
 * Counts logical lines in pasted text (trailing newline does not add a blank line).
 */
export function countLines(text: string): number {
  if (text === "") {
    return 0;
  }
  const normalized = text.replace(/\r\n/g, "\n").replace(/\r/g, "\n");
  const parts = normalized.split("\n");
  if (parts.length > 0 && parts[parts.length - 1] === "") {
    return parts.length - 1;
  }
  return parts.length;
}

/**
 * Wraps pasted text in a fenced Markdown code block.
 */
export function fenceMarkdown(text: string, language: string = ""): string {
  const body = text.replace(/\n$/, "");
  let ticks = "```";
  while (body.includes(ticks)) {
    ticks += "`";
  }
  return `${ticks}${language}\n${body}\n${ticks}`;
}

/**
 * Classifies clipboard text for smart paste: long chip, code block, or default.
 */
export function classifyPaste(text: string): PasteKind {
  if (text.trim() === "") {
    return "plain";
  }
  const lines = countLines(text);
  if (lines >= LONG_PASTE_MIN_LINES || text.length >= LONG_PASTE_MIN_CHARS) {
    return "long";
  }
  if (looksLikeCodeOrLog(text, lines)) {
    return "code";
  }
  return "plain";
}

function looksLikeCodeOrLog(text: string, lineCount: number): boolean {
  if (lineCount < CODE_PASTE_MIN_LINES) {
    return false;
  }
  if (STACK_TRACE.test(text)) {
    return true;
  }
  const normalized = text.replace(/\r\n/g, "\n").replace(/\r/g, "\n");
  const rows = normalized.split("\n").filter((line, index, all) => {
    if (index === all.length - 1 && line === "") {
      return false;
    }
    return true;
  });
  if (rows.length < CODE_PASTE_MIN_LINES) {
    return false;
  }
  const indented = rows.filter((line) => /^[\t ]{2,}|\t/.test(line)).length;
  const symbolic = rows.filter((line) => SYMBOL_HEAVY.test(line)).length;
  const threshold = rows.length * 0.5;
  return indented >= threshold || symbolic >= threshold;
}
