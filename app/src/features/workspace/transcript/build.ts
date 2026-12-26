import type { AgentEvent, AgentEventKind, ToolCallStatus } from "../../../generated";
import { sessionEventText } from "./format";
import type { TranscriptItem } from "./types";

type ToolItem = Extract<TranscriptItem, { readonly type: "tool" }>;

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
  const toolRowByCall = new Map<string, { at: number; item: ToolItem }>();
  let index = 0;
  while (index < events.length) {
    const event = events[index]!;
    const kind = event.kind;
    if (kind.type === "user_message") {
      items.push({
        type: "user",
        id: String(event.seq),
        text: kind.text,
        attachments: kind.attachments ?? [],
        at: event.at,
      });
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
      const existing = toolRowByCall.get(kind.call_id);
      if (existing != null) {
        // A later event for the same call (real command / path / counts): refresh the same row.
        const refreshed = refreshTool(existing.item, kind);
        items[existing.at] = refreshed;
        toolRowByCall.set(kind.call_id, { at: existing.at, item: refreshed });
        index += 1;
        continue;
      }
      const result = resultByCall.get(kind.call_id);
      const status = resolveToolStatus(events, index, result?.status);
      const item: ToolItem = {
        type: "tool",
        id: String(event.seq),
        callId: kind.call_id,
        title: kind.title,
        toolKind: kind.tool_kind,
        ...toolExtras(kind),
        ...(status != null ? { status } : {}),
        output: result?.output,
      };
      toolRowByCall.set(kind.call_id, { at: items.length, item });
      items.push(item);
      index += 1;
      continue;
    }
    if (
      kind.type === "tool_result" ||
      kind.type === "usage" ||
      kind.type === "context_usage" ||
      kind.type === "turn_finished" ||
      kind.type === "compacted"
    ) {
      index += 1;
      continue;
    }
    if (kind.type === "session_closed" || kind.type === "session_resumed") {
      items.push({
        type: "session",
        id: String(event.seq),
        closed: kind.type === "session_closed",
        text: sessionEventText(kind),
      });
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

type ToolCallKind = Extract<AgentEventKind, { readonly type: "tool_call" }>;

function toolExtras(kind: ToolCallKind): Partial<ToolItem> {
  return {
    ...(kind.description != null ? { description: kind.description } : {}),
    ...(kind.added != null ? { added: kind.added } : {}),
    ...(kind.removed != null ? { removed: kind.removed } : {}),
  };
}

/** Takes the update's title; keeps the first kind and earlier extras the update lacks. */
function refreshTool(item: ToolItem, kind: ToolCallKind): ToolItem {
  return {
    ...item,
    title: kind.title,
    toolKind: kind.tool_kind === "other" ? item.toolKind : kind.tool_kind,
    ...toolExtras(kind),
  };
}
