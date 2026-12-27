import type {
  AgentEventKind,
  PermissionRequest,
  SleepReason,
  ToolCallStatus,
  ToolKind,
} from "../../../generated";
import {
  TOOL_OUTPUT_COLLAPSE_CHARS,
  TOOL_OUTPUT_COLLAPSE_LINES,
  type TranscriptItem,
} from "./types";

type NonToolTranscriptItem = Exclude<TranscriptItem, { readonly type: "tool" }>;

/** A permission row with its title from the pending store, so a redraw gets the same object. */
const titledRows = new WeakMap<TranscriptItem, TranscriptItem>();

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
    if (toolTitle == null || toolTitle === "" || toolTitle === item.toolTitle) {
      result.push(item);
      continue;
    }
    let titled = titledRows.get(item);
    if (titled?.type !== "permission" || titled.toolTitle !== toolTitle) {
      titled = { ...item, toolTitle };
      titledRows.set(item, titled);
    }
    result.push(titled);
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
    case "session":
      return item.text;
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
 * Toggle text for a tool result: "Show result (N lines)" / "Hide result", or the diff variant.
 */
export function toolResultToggleLabel(
  isDiff: boolean,
  expanded: boolean,
  lineCount: number,
): string {
  const noun = isDiff ? "diff" : "result";
  return expanded ? `Hide ${noun}` : `Show ${noun} (${lineCount} lines)`;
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

type SessionEventKind = Extract<
  AgentEventKind,
  { readonly type: "session_closed" } | { readonly type: "session_resumed" }
>;

/**
 * Timeline line for a closed or reopened agent session.
 */
export function sessionEventText(kind: SessionEventKind): string {
  if (kind.type === "session_resumed") {
    return kind.fresh
      ? "Started a fresh session; context restored from task notes"
      : "Session resumed";
  }
  return `Session closed to free memory (${sleepReasonText(kind.reason)})`;
}

/** Short reason in the "Session closed" line. */
export function sleepReasonText(reason: SleepReason): string {
  switch (reason.type) {
    case "idle_timeout":
      return `idle ${reason.minutes} min`;
    case "task_done":
      return "task approved";
    case "low_memory":
      return `memory at ${reason.used_percent} %`;
    case "slot_needed":
      return "slot needed";
    case "manual":
      return "by you";
    case "daemon_restart":
      return "after restart";
    default: {
      const _exhaustive: never = reason;
      return _exhaustive;
    }
  }
}
