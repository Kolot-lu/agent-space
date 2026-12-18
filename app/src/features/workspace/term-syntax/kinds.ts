import { token } from "nsh";
import type { TextViewInline } from "nsh/base";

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

export function styled(text: string, kind: TermSyntaxKind): TextViewInline {
  return {
    type: "textStyle",
    color: token(SYNTAX_TOKEN[kind]),
    content: [{ type: "text", text }],
  };
}
