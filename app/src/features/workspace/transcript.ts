import type {
  AgentEvent,
  PermissionRequest,
  PlanEntry,
  ToolCallStatus,
  ToolKind,
} from "../../generated";

/**
 * One feed / activity row after grouping raw {@link AgentEvent}s.
 * Ids stay stable across re-grouping (first event `seq`) so a streaming
 * message keeps its list key while chunks append.
 */
export type TranscriptItem =
  | { readonly type: "user"; readonly id: string; readonly text: string }
  | {
      readonly type: "message";
      readonly id: string;
      readonly text: string;
      /** True while no turn-ending event has followed this reply's chunks. */
      readonly streaming: boolean;
    }
  | { readonly type: "thought"; readonly id: string; readonly text: string }
  | {
      readonly type: "tool";
      readonly id: string;
      readonly callId: string;
      readonly title: string;
      readonly toolKind: ToolKind;
      /** Absent when the turn ended with no result (no badge). */
      readonly status?: ToolCallStatus;
      readonly output?: string;
    }
  | { readonly type: "started"; readonly id: string }
  | { readonly type: "error"; readonly id: string; readonly message: string }
  | {
      readonly type: "limit";
      readonly id: string;
      readonly kind: string;
      readonly resetsAt?: number;
      readonly message: string;
    }
  | {
      readonly type: "exited";
      readonly id: string;
      readonly exitCode?: number;
    }
  | {
      readonly type: "plan";
      readonly id: string;
      readonly entries: readonly PlanEntry[];
    }
  | {
      readonly type: "permission";
      readonly id: string;
      readonly requestId: string;
      /** Tool title when known from the pending store or a paired tool row. */
      readonly toolTitle?: string;
    };

/** Max lines shown for tool output before the "Show all" toggle. */
export const TOOL_OUTPUT_COLLAPSE_LINES = 6;

/** Max characters in the collapsed tool-output preview before "Show all". */
export const TOOL_OUTPUT_COLLAPSE_CHARS = 600;

/**
 * Groups sorted agent events into transcript items: consecutive assistant /
 * thought chunks become one message, tool_call + tool_result fold by call_id,
 * usage and turn_finished are not rows.
 *
 * Callers must pass events already ordered by `seq` ({@link mergeAgentEvents}).
 */
export function buildTranscriptItems(
  events: readonly AgentEvent[],
): TranscriptItem[] {
  const resultByCall = collectToolResults(events);
  const items: TranscriptItem[] = [];
  let index = 0;
  while (index < events.length) {
    const event = events[index]!;
    const kind = event.kind;
    if (kind.type === "user_message") {
      items.push({ type: "user", id: String(event.seq), text: kind.text });
      index += 1;
      continue;
    }
    if (kind.type === "assistant_text") {
      const { text, nextIndex, id } = joinTextRun(events, index, "assistant_text");
      items.push({
        type: "message",
        id,
        text,
        streaming: isAssistantReplyStreaming(events, nextIndex),
      });
      index = nextIndex;
      continue;
    }
    if (kind.type === "thought") {
      const { text, nextIndex, id } = joinTextRun(events, index, "thought");
      items.push({ type: "thought", id, text });
      index = nextIndex;
      continue;
    }
    if (kind.type === "tool_call") {
      const result = resultByCall.get(kind.call_id);
      const status = resolveToolStatus(events, index, result?.status);
      items.push({
        type: "tool",
        id: String(event.seq),
        callId: kind.call_id,
        title: kind.title,
        toolKind: kind.tool_kind,
        ...(status != null ? { status } : {}),
        output: result?.output,
      });
      index += 1;
      continue;
    }
    if (kind.type === "tool_result" || kind.type === "usage" || kind.type === "turn_finished") {
      index += 1;
      continue;
    }
    if (kind.type === "started") {
      items.push({ type: "started", id: String(event.seq) });
      index += 1;
      continue;
    }
    if (kind.type === "error") {
      items.push({
        type: "error",
        id: String(event.seq),
        message: kind.message,
      });
      index += 1;
      continue;
    }
    if (kind.type === "limit_hit") {
      items.push({
        type: "limit",
        id: String(event.seq),
        kind: kind.kind,
        ...(kind.resets_at != null ? { resetsAt: kind.resets_at } : {}),
        message: kind.message,
      });
      index += 1;
      continue;
    }
    if (kind.type === "exited") {
      items.push({
        type: "exited",
        id: String(event.seq),
        exitCode: kind.exit_code,
      });
      index += 1;
      continue;
    }
    if (kind.type === "plan") {
      items.push({
        type: "plan",
        id: String(event.seq),
        entries: kind.entries,
      });
      index += 1;
      continue;
    }
    if (kind.type === "permission_requested") {
      items.push({
        type: "permission",
        id: String(event.seq),
        requestId: kind.request_id,
        toolTitle: previousToolTitle(items),
      });
      index += 1;
      continue;
    }
    const _exhaustive: never = kind;
    return _exhaustive;
  }
  return items;
}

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

type NonToolTranscriptItem = Exclude<TranscriptItem, { readonly type: "tool" }>;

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

function collectToolResults(
  events: readonly AgentEvent[],
): Map<string, { status: ToolCallStatus; output?: string }> {
  const resultByCall = new Map<string, { status: ToolCallStatus; output?: string }>();
  for (const event of events) {
    if (event.kind.type === "tool_result") {
      resultByCall.set(event.kind.call_id, {
        status: event.kind.status,
        output: event.kind.output,
      });
    }
  }
  return resultByCall;
}

/**
 * Result status when present; `in_progress` while the turn is still open;
 * `undefined` (no badge) once turn_finished / exited / error closed the turn
 * without a result.
 */
function resolveToolStatus(
  events: readonly AgentEvent[],
  callIndex: number,
  resultStatus: ToolCallStatus | undefined,
): ToolCallStatus | undefined {
  if (resultStatus != null) {
    return resultStatus;
  }
  if (turnClosedAfter(events, callIndex)) {
    return undefined;
  }
  return "in_progress";
}

function turnClosedAfter(
  events: readonly AgentEvent[],
  callIndex: number,
): boolean {
  for (let i = callIndex + 1; i < events.length; i += 1) {
    const type = events[i]!.kind.type;
    if (
      type === "turn_finished" ||
      type === "exited" ||
      type === "error" ||
      type === "limit_hit"
    ) {
      return true;
    }
  }
  return false;
}

function joinTextRun(
  events: readonly AgentEvent[],
  start: number,
  type: "assistant_text" | "thought",
): { text: string; nextIndex: number; id: string } {
  const first = events[start]!;
  const parts: string[] = [];
  let index = start;
  while (index < events.length) {
    const kind = events[index]!.kind;
    if (kind.type !== type) {
      break;
    }
    parts.push(kind.text);
    index += 1;
  }
  return {
    text: parts.join(""),
    nextIndex: index,
    id: String(first.seq),
  };
}

/**
 * A reply is still streaming when nothing after its last chunk has closed the
 * turn or started another row (tool, thought, user message, …). Trailing
 * `usage` alone does not end streaming; `turn_finished` / error / exited do.
 */
function isAssistantReplyStreaming(
  events: readonly AgentEvent[],
  afterIndex: number,
): boolean {
  for (let i = afterIndex; i < events.length; i += 1) {
    const type = events[i]!.kind.type;
    if (type === "usage") {
      continue;
    }
    return false;
  }
  return true;
}

function previousToolTitle(items: readonly TranscriptItem[]): string | undefined {
  for (let i = items.length - 1; i >= 0; i -= 1) {
    const item = items[i]!;
    if (item.type === "tool") {
      return item.title;
    }
  }
  return undefined;
}
