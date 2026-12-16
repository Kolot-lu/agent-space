import { fenceMarkdown } from "./paste";

export type LongPasteChip = {
  readonly id: string;
  readonly text: string;
  readonly lineCount: number;
  readonly open: boolean;
};

/**
 * Joins the editor's Markdown with long-paste chips (each a fenced block).
 */
export function composeComposerMarkdown(
  editorMarkdown: string,
  longPastes: readonly LongPasteChip[],
): string {
  const fences = longPastes
    .map((paste) => fenceMarkdown(paste.text))
    .join("\n\n");
  const body = editorMarkdown.trim();
  if (body === "" && fences === "") {
    return "";
  }
  if (fences === "") {
    return editorMarkdown;
  }
  if (body === "") {
    return fences;
  }
  return `${editorMarkdown.replace(/\s+$/, "")}\n\n${fences}`;
}
