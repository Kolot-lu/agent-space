import { Text, View } from "nsh";
import type { AgentEvent, AgentEventKind, ToolCallStatus } from "../../generated";
import { Badge, type StatusKind } from "../../ui";

export type ActivityRowModel = {
  readonly id: string;
  readonly event: AgentEvent;
  /** Status from a paired `tool_result` when this row is a `tool_call`. */
  readonly toolStatus?: ToolCallStatus;
  /** Output text from a paired `tool_result`. */
  readonly toolOutput?: string;
};

/**
 * One activity timeline row. Exhaustive over {@link AgentEventKind}.
 */
export function ActivityRow(props: { readonly item: ActivityRowModel }) {
  const { event, toolStatus, toolOutput } = props.item;
  const kind = event.kind;
  switch (kind.type) {
    case "started":
      return row("Started", "dim");
    case "assistant_text":
      return (
        <View testID={`activity-row-${event.seq}`} class="py-0.5">
          <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
            {kind.text}
          </Text>
        </View>
      );
    case "thought":
      return (
        <View testID={`activity-row-${event.seq}`} class="py-0.5">
          <Text class="font-mono text-[12px] leading-[18px] text-term-dim">
            {kind.text}
          </Text>
        </View>
      );
    case "tool_call":
      return (
        <View
          testID={`activity-row-${event.seq}`}
          class="py-0.5 gap-1"
        >
          <View class="flex-row items-center gap-2 flex-wrap">
            <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
              {kind.title}
            </Text>
            <Text class="font-mono text-[11px] leading-[16px] text-term-dim">
              {kind.tool_kind}
            </Text>
            <Badge
              status={toolStatusKind(toolStatus ?? "pending")}
              label={toolStatusLabel(toolStatus ?? "pending")}
              testID={`activity-tool-status-${kind.call_id}`}
            />
          </View>
          <If when={toolOutput != null && toolOutput !== ""}>
            <Text class="font-mono text-[11px] leading-[16px] text-term-dim">
              {toolOutput}
            </Text>
          </If>
        </View>
      );
    case "tool_result":
      return (
        <View testID={`activity-row-${event.seq}`} class="py-0.5">
          <Text class="font-mono text-[12px] leading-[18px] text-term-dim">
            result · {kind.call_id} · {kind.status}
            {kind.output != null && kind.output !== "" ? `\n${kind.output}` : ""}
          </Text>
        </View>
      );
    case "plan":
      return (
        <View testID={`activity-row-${event.seq}`} class="py-0.5 gap-0.5">
          <Text class="font-mono text-[12px] leading-[18px] text-term-dim">Plan</Text>
          <Each of={kind.entries}>
            {(entry) => (
              <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
                [{entry().status}] {entry().content}
              </Text>
            )}
          </Each>
        </View>
      );
    case "permission_requested":
      return (
        <View
          testID={`activity-row-${event.seq}`}
          class="py-1 px-1.5 rounded-(--radius) bg-s-perm-bg flex-row items-center gap-2"
        >
          <Badge status="permission" label="Permission" />
          <Text class="font-mono text-[12px] leading-[18px] text-s-perm">
            {kind.request_id}
          </Text>
        </View>
      );
    case "usage":
      return row(
        `usage in=${kind.usage.input} out=${kind.usage.output}`,
        "dim",
        event.seq,
      );
    case "turn_finished":
      return row(`Turn finished · ${kind.stop_reason}`, "dim", event.seq);
    case "error":
      return (
        <View testID={`activity-row-${event.seq}`} class="py-0.5">
          <Text class="font-mono text-[12px] leading-[18px] text-s-fail">
            {kind.message}
          </Text>
        </View>
      );
    case "exited":
      return row(
        kind.exit_code != null ? `Exited · ${kind.exit_code}` : "Exited",
        "dim",
        event.seq,
      );
    default: {
      const _exhaustive: never = kind;
      return _exhaustive;
    }
  }
}

/**
 * Plain-text summary of an event kind for tests / snapshots.
 */
export function activityRowText(
  kind: AgentEventKind,
  toolStatus?: ToolCallStatus,
): string {
  switch (kind.type) {
    case "started":
      return "Started";
    case "assistant_text":
      return kind.text;
    case "thought":
      return kind.text;
    case "tool_call":
      return `${kind.title} · ${kind.tool_kind} · ${toolStatusLabel(toolStatus ?? "pending")}`;
    case "tool_result":
      return `result · ${kind.call_id} · ${kind.status}${kind.output ? `\n${kind.output}` : ""}`;
    case "plan":
      return `Plan\n${kind.entries.map((e) => `[${e.status}] ${e.content}`).join("\n")}`;
    case "permission_requested":
      return `Permission · ${kind.request_id}`;
    case "usage":
      return `usage in=${kind.usage.input} out=${kind.usage.output}`;
    case "turn_finished":
      return `Turn finished · ${kind.stop_reason}`;
    case "error":
      return kind.message;
    case "exited":
      return kind.exit_code != null ? `Exited · ${kind.exit_code}` : "Exited";
    default: {
      const _exhaustive: never = kind;
      return _exhaustive;
    }
  }
}

/**
 * Pairs tool_call rows with later tool_result by `call_id`.
 * Matched results are folded into the call row (status + output); unpaired
 * results still appear on their own.
 */
export function buildActivityRows(events: readonly AgentEvent[]): ActivityRowModel[] {
  const resultByCall = new Map<string, Extract<AgentEventKind, { type: "tool_result" }>>();
  const pairedCalls = new Set<string>();
  for (const event of events) {
    if (event.kind.type === "tool_result") {
      resultByCall.set(event.kind.call_id, event.kind);
    }
  }
  for (const event of events) {
    if (event.kind.type === "tool_call" && resultByCall.has(event.kind.call_id)) {
      pairedCalls.add(event.kind.call_id);
    }
  }
  const rows: ActivityRowModel[] = [];
  for (const event of events) {
    if (event.kind.type === "tool_result" && pairedCalls.has(event.kind.call_id)) {
      continue;
    }
    if (event.kind.type === "tool_call") {
      const result = resultByCall.get(event.kind.call_id);
      rows.push({
        id: String(event.seq),
        event,
        toolStatus: result?.status,
        toolOutput: result?.output,
      });
      continue;
    }
    rows.push({ id: String(event.seq), event });
  }
  return rows;
}

function row(text: string, tone: "fg" | "dim", seq?: number) {
  return (
    <View testID={seq != null ? `activity-row-${seq}` : undefined} class="py-0.5">
      <Text
        class={[
          "font-mono text-[12px] leading-[18px]",
          tone === "dim" ? "text-term-dim" : "text-term-fg",
        ].join(" ")}
      >
        {text}
      </Text>
    </View>
  );
}

function toolStatusKind(status: ToolCallStatus): StatusKind {
  switch (status) {
    case "pending":
      return "queued";
    case "in_progress":
      return "running";
    case "completed":
      return "done";
    case "failed":
      return "failed";
    default: {
      const _exhaustive: never = status;
      return _exhaustive;
    }
  }
}

function toolStatusLabel(status: ToolCallStatus): string {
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
