import { token } from "nsh";
import type { RichEditorClasses, RichEditorStyles } from "nsh/base";

/**
 * Composer Markdown look on the card surface (bold, inline code, lists, quote,
 * code block panel). Feed replies use term-* tokens on the log panel; this map
 * mirrors the same part names with surface tokens.
 *
 * Code fonts: `font-mono` class for paint + {@link COMPOSER_EDITOR_STYLES}
 * `fontFamily` from `token("font-mono")` for RichEditor measurement.
 */
export const COMPOSER_EDITOR_CLASSES: RichEditorClasses = {
  root: "min-w-0",
  content: "px-2.5 py-2 text-[13px] leading-[18px] text-foreground",
  placeholder: "text-fg-3",
  caret: "bg-foreground",
  bulletMarker: "text-fg-3",
  orderedMarker: "text-fg-3",
  nodes: {
    paragraph: "text-[13px] leading-[18px] text-foreground",
    heading: "font-semibold text-foreground",
    "heading[level=1]": "text-[15px] leading-[20px]",
    "heading[level=2]": "text-[14px] leading-[18px]",
    "heading[level=3]": "text-[13px] leading-[18px]",
    blockquote: "border-l-2 border-border pl-2.5 text-fg-2",
    codeBlock:
      "font-mono min-w-0 max-w-full rounded-(--radius-panel) border border-border bg-surface-2 overflow-hidden text-[11px] leading-[16px] text-foreground p-2",
    bulletList: "pl-5 gap-0.5",
    orderedList: "pl-5 gap-0.5",
    listItem: "text-[13px] leading-[18px] text-foreground",
  },
  marks: {
    bold: "font-semibold text-foreground",
    italic: "italic text-foreground",
    code: "font-mono text-[11px] leading-[16px] text-foreground bg-surface-2 border border-border rounded-(--radius-kbd) px-1",
    link: "text-primary underline",
  },
};

/** Mono for code marks/blocks — required for RichEditor measurement/layout. */
export const COMPOSER_EDITOR_STYLES: RichEditorStyles = {
  nodes: {
    codeBlock: { fontFamily: token("font-mono") },
  },
  marks: {
    code: { fontFamily: token("font-mono") },
  },
};
