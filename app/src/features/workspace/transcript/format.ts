import type { PermissionRequest, ToolCallStatus, ToolKind } from "../../../generated";
import {
  TOOL_OUTPUT_COLLAPSE_CHARS,
  TOOL_OUTPUT_COLLAPSE_LINES,
  type TranscriptItem,
} from "./types";

type NonToolTranscriptItem = Exclude<TranscriptItem, { readonly type: "tool" }>;

/**
 * Keeps only still-pending permission rows and fills titles from the pending store.
 */
export function visibleTranscriptItems(
  items: readonly TranscriptItem[],
  pending: readonly PermissionRequest[],
): TranscriptItem[] {
  const pendingById = new Map(pending.map((request) => [request.id, request]));
  const result: TranscriptItem[] = [];
  for (const item of items) {
    if (item.type !== "permission") {
      result.push(item);
      continue;
    }
    const request = pendingById.get(item.requestId);
    if (request == null) {
      continue;
    }
    const toolTitle =
      request.tool_title !== ""
        ? request.tool_title
        : item.toolTitle;
    result.push(
      toolTitle != null && toolTitle !== ""
        ? { ...item, toolTitle }
        : item,
    );
  }
  return result;
}

/**
 * Shared plain text for non-tool transcript rows (copy menu + summaries).
 */
export function formatNonToolTranscriptText(item: NonToolTranscriptItem): string {
  switch (item.type) {
    case "user":
    case "message":
    case "thought":
      return item.text;
    case "started":
      return "Started";
    case "error":
      return item.message;
    case "limit":
      return item.message;
    case "exited":
      return item.exitCode != null ? `Exited · ${item.exitCode}` : "Exited";
    case "plan":
      return `Plan\n${item.entries.map((e) => `[${e.status}] ${e.content}`).join("\n")}`;
    case "permission": {
      const title =
        item.toolTitle != null && item.toolTitle !== ""
          ? item.toolTitle
          : "tool";
      return `Waiting for your approval · ${title}`;
    }
    default: {
      const _exhaustive: never = item;
      return _exhaustive;
    }
  }
}

/**
 * Plain-text summary of a transcript item for tests / snapshots.
 */
export function transcriptItemText(item: TranscriptItem): string {
  if (item.type === "tool") {
    const statusPart =
      item.status != null ? ` · ${toolStatusLabel(item.status)}` : "";
    const outputPart =
      item.output != null && item.output !== "" ? `\n${item.output}` : "";
    return `${item.title} · ${item.toolKind}${statusPart}${outputPart}`;
  }
  return formatNonToolTranscriptText(item);
}

/**
 * Label shown on a tool row for a {@link ToolCallStatus}.
 */
export function toolStatusLabel(status: ToolCallStatus): string {
  switch (status) {
    case "pending":
      return "pending";
    case "in_progress":
      return "running";
    case "completed":
      return "ok";
    case "failed":
      return "failed";
    default: {
      const _exhaustive: never = status;
      return _exhaustive;
    }
  }
}

/**
 * Splits tool output into lines and reports whether it should collapse
 * (by line count and/or preview character length).
 */
export function toolOutputLines(output: string): {
  readonly lines: readonly string[];
  readonly collapsed: readonly string[];
  readonly isCollapsible: boolean;
} {
  const lines = output.split("\n");
  const lineCollapsible = lines.length > TOOL_OUTPUT_COLLAPSE_LINES;
  let collapsed = lineCollapsible
    ? lines.slice(0, TOOL_OUTPUT_COLLAPSE_LINES)
    : lines;
  let preview = collapsed.join("\n");
  let charCollapsible = false;
  if (preview.length > TOOL_OUTPUT_COLLAPSE_CHARS) {
    preview = truncateAtCharBoundary(preview, TOOL_OUTPUT_COLLAPSE_CHARS);
    collapsed = preview.split("\n");
    charCollapsible = true;
  }
  return {
    lines,
    collapsed,
    isCollapsible: lineCollapsible || charCollapsible,
  };
}

/**
 * Label for a tool kind in the Feed; empty when the kind is uninformative.
 */
export function toolKindLabel(kind: ToolKind): string {
  return kind === "other" ? "" : kind;
}

/**
 * Truncates `text` to at most `maxChars` code units, never splitting a surrogate pair,
 * and appends an ellipsis.
 */
export function truncateAtCharBoundary(text: string, maxChars: number): string {
  if (text.length <= maxChars) {
    return text;
  }
  const last = text.charCodeAt(maxChars - 1);
  const end = last >= 0xd800 && last <= 0xdbff ? maxChars - 1 : maxChars;
  return `${text.slice(0, end)}…`;
}
