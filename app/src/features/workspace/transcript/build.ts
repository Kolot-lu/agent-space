import type { AgentEvent, AgentEventKind, ToolCallStatus } from "../../../generated";
import { sessionEventText } from "./format";
import type { TranscriptItem } from "./types";

type ToolItem = Extract<TranscriptItem, { readonly type: "tool" }>;

type ToolResult = { readonly status: ToolCallStatus; readonly output?: string };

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
  const builder = createTranscriptBuilder();
  for (const event of events) {
    builder.append(event);
  }
  return builder.items;
}

/**
 * Groups events one at a time, in `seq` order. An event costs the same after a long history
 * as after a short one, and a row it does not change stays the same object.
 */
export function createTranscriptBuilder() {
  const items: TranscriptItem[] = [];
  /** When each row started, by the row's index. Rows are never removed or reordered. */
  const ats: number[] = [];
  const resultByCall = new Map<string, ToolResult>();
  const rowByCall = new Map<string, number>();
  /** Tool rows that show `in_progress` because they have no result yet. */
  const running = new Set<number>();
  let previous: AgentEventKind["type"] | null = null;
  /** The reply row that may still get chunks. */
  let replying: number | null = null;

  function push(item: TranscriptItem, at: number): void {
    items.push(item);
    ats.push(at);
  }

  /** Adds `text` to the run the previous event belongs to. */
  function extendRun(text: string): void {
    const run = items[items.length - 1] as Extract<TranscriptItem, { readonly text: string }>;
    items[items.length - 1] = { ...run, text: run.text + text };
  }

  /**
   * A reply stops streaming at the first event after its chunks that is not `usage`.
   * True when a row changed.
   */
  function closeReply(): boolean {
    if (replying == null) {
      return false;
    }
    const reply = items[replying] as Extract<TranscriptItem, { readonly type: "message" }>;
    items[replying] = { ...reply, streaming: false };
    replying = null;
    return true;
  }

  /** The turn is over: calls without a result lose their badge. True when a row changed. */
  function closeTools(): boolean {
    const changed = running.size > 0;
    for (const index of running) {
      const { status: _status, ...item } = items[index] as ToolItem;
      items[index] = item;
    }
    running.clear();
    return changed;
  }

  function toolCall(event: AgentEvent, kind: ToolCallKind): void {
    const existing = rowByCall.get(kind.call_id);
    if (existing != null) {
      // A later event for the same call (real command / path / counts): refresh the same row.
      items[existing] = refreshTool(items[existing] as ToolItem, kind);
      return;
    }
    const result = resultByCall.get(kind.call_id);
    if (result == null) {
      running.add(items.length);
    }
    rowByCall.set(kind.call_id, items.length);
    push(
      {
        type: "tool",
        id: String(event.seq),
        callId: kind.call_id,
        title: kind.title,
        toolKind: kind.tool_kind,
        ...toolExtras(kind),
        status: result?.status ?? "in_progress",
        output: result?.output,
      },
      event.at,
    );
  }

  /** Adds the next event; true when a row was added or changed. */
  function append(event: AgentEvent): boolean {
    const kind = event.kind;
    const last = previous;
    previous = kind.type;
    const continues = last === kind.type;
    const ended =
      kind.type !== "usage" && !(kind.type === "assistant_text" && continues) && closeReply();
    switch (kind.type) {
      case "user_message":
        push(
          {
            type: "user",
            id: String(event.seq),
            text: kind.text,
            attachments: kind.attachments ?? [],
            at: event.at,
          },
          event.at,
        );
        return true;
      case "assistant_text":
        if (continues) {
          extendRun(kind.text);
        } else {
          push({ type: "message", id: String(event.seq), text: kind.text, streaming: true }, event.at);
          replying = items.length - 1;
        }
        return true;
      case "thought":
        if (continues) {
          extendRun(kind.text);
        } else {
          push({ type: "thought", id: String(event.seq), text: kind.text }, event.at);
        }
        return true;
      case "tool_call":
        toolCall(event, kind);
        return true;
      case "tool_result": {
        resultByCall.set(kind.call_id, { status: kind.status, output: kind.output });
        const index = rowByCall.get(kind.call_id);
        if (index == null) {
          return ended;
        }
        running.delete(index);
        items[index] = { ...(items[index] as ToolItem), status: kind.status, output: kind.output };
        return true;
      }
      case "usage":
      case "context_usage":
      case "compacted":
        return ended;
      case "turn_finished":
        return closeTools() || ended;
      case "session_closed":
      case "session_resumed":
        push(
          {
            type: "session",
            id: String(event.seq),
            closed: kind.type === "session_closed",
            text: sessionEventText(kind),
          },
          event.at,
        );
        return true;
      case "started":
        push({ type: "started", id: String(event.seq) }, event.at);
        return true;
      case "error":
        closeTools();
        push({ type: "error", id: String(event.seq), message: kind.message }, event.at);
        return true;
      case "limit_hit":
        closeTools();
        push(
          {
            type: "limit",
            id: String(event.seq),
            kind: kind.kind,
            ...(kind.resets_at != null ? { resetsAt: kind.resets_at } : {}),
            message: kind.message,
          },
          event.at,
        );
        return true;
      case "exited":
        closeTools();
        push({ type: "exited", id: String(event.seq), exitCode: kind.exit_code }, event.at);
        return true;
      case "plan":
        push({ type: "plan", id: String(event.seq), entries: kind.entries }, event.at);
        return true;
      case "permission_requested":
        push(
          {
            type: "permission",
            id: String(event.seq),
            requestId: kind.request_id,
            toolTitle: previousToolTitle(items),
          },
          event.at,
        );
        return true;
      default: {
        const _exhaustive: never = kind;
        return _exhaustive;
      }
    }
  }

  return { items, ats, append };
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
