import { Text, View } from "nsh";
import type { ToolCallStatus } from "../../generated";
import { Badge, type StatusKind } from "../../ui";
import {
  toolOutputLines,
  toolStatusLabel,
  type TranscriptItem,
} from "./transcript";

export type ActivityRowProps = {
  readonly item: () => TranscriptItem;
  /** Whether a collapsible tool output is expanded (keyed outside the row). */
  readonly isOutputExpanded?: (itemId: string) => boolean;
  readonly onToggleOutput?: (itemId: string) => void;
};

/**
 * One activity timeline row. Reads `item()` on every paint so List recycling
 * never shows another row's content, and streaming text / tool status update
 * in place.
 */
export function ActivityRow(props: ActivityRowProps) {
  return (
    <View
      testID={`activity-row-${props.item().id}`}
      class="py-0.5 gap-1 min-w-0"
    >
      <If when={props.item().type === "user"}>
        <View class="items-end pl-10">
          <View class="max-w-full rounded-[10px] border border-border bg-surface-2 px-3 py-2.5">
            <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
              {() => {
                const item = props.item();
                return item.type === "user" ? item.text : "";
              }}
            </Text>
          </View>
        </View>
      </If>
      <If when={props.item().type === "message"}>
        <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
          {() => {
            const item = props.item();
            return item.type === "message" ? item.text : "";
          }}
        </Text>
      </If>
      <If when={props.item().type === "thought"}>
        <Text class="font-mono text-[12px] leading-[18px] text-term-dim">
          {() => {
            const item = props.item();
            return item.type === "thought" ? item.text : "";
          }}
        </Text>
      </If>
      <If when={props.item().type === "tool"}>
        <ToolRow
          item={props.item}
          isOutputExpanded={props.isOutputExpanded}
          onToggleOutput={props.onToggleOutput}
        />
      </If>
      <If when={props.item().type === "started"}>
        <DimText text="Started" />
      </If>
      <If when={props.item().type === "error"}>
        <Text class="font-mono text-[12px] leading-[18px] text-s-fail">
          {() => {
            const item = props.item();
            return item.type === "error" ? item.message : "";
          }}
        </Text>
      </If>
      <If when={props.item().type === "exited"}>
        <Text class="font-mono text-[12px] leading-[18px] text-term-dim">
          {() => {
            const item = props.item();
            if (item.type !== "exited") {
              return "";
            }
            return item.exitCode != null ? `Exited · ${item.exitCode}` : "Exited";
          }}
        </Text>
      </If>
      <If when={props.item().type === "plan"}>
        <PlanRow item={props.item} />
      </If>
      <If when={props.item().type === "permission"}>
        <View
          testID={`activity-permission-${props.item().id}`}
          class="py-1 px-1.5 rounded-(--radius) bg-s-perm-bg"
        >
          <Text class="font-mono text-[12px] leading-[18px] text-s-perm">
            {() => {
              const item = props.item();
              if (item.type !== "permission") {
                return "";
              }
              const title =
                item.toolTitle != null && item.toolTitle !== ""
                  ? item.toolTitle
                  : "tool";
              return `Waiting for your approval · ${title}`;
            }}
          </Text>
        </View>
      </If>
    </View>
  );
}

function ToolRow(props: {
  readonly item: () => TranscriptItem;
  readonly isOutputExpanded?: (itemId: string) => boolean;
  readonly onToggleOutput?: (itemId: string) => void;
}) {
  return (
    <View class="gap-1 min-w-0">
      <View class="flex-row items-center gap-2 flex-wrap">
        <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
          {() => {
            const item = props.item();
            return item.type === "tool" ? item.title : "";
          }}
        </Text>
        <Text class="font-mono text-[11px] leading-[16px] text-term-dim">
          {() => {
            const item = props.item();
            return item.type === "tool" ? item.toolKind : "";
          }}
        </Text>
        <If
          when={(() => {
            const item = props.item();
            return item.type === "tool" && item.status != null;
          })()}
        >
          <ToolStatusBadge
            status={() => {
              const item = props.item();
              return item.type === "tool" ? (item.status ?? "pending") : "pending";
            }}
            callId={() => {
              const item = props.item();
              return item.type === "tool" ? item.callId : "";
            }}
          />
        </If>
      </View>
      <If
        when={(() => {
          const item = props.item();
          return item.type === "tool" && item.output != null && item.output !== "";
        })()}
      >
        <ToolOutput
          item={props.item}
          isOutputExpanded={props.isOutputExpanded}
          onToggleOutput={props.onToggleOutput}
        />
      </If>
    </View>
  );
}

function ToolOutput(props: {
  readonly item: () => TranscriptItem;
  readonly isOutputExpanded?: (itemId: string) => boolean;
  readonly onToggleOutput?: (itemId: string) => void;
}) {
  function toolItem(): Extract<TranscriptItem, { type: "tool" }> | null {
    const item = props.item();
    return item.type === "tool" ? item : null;
  }
  const initialId = toolItem()?.id ?? "tool";
  return (
    <View class="gap-0.5 min-w-0" testID={`activity-tool-output-${initialId}`}>
      <Text class="font-mono text-[11px] leading-[16px] text-term-dim">
        {() => {
          const item = toolItem();
          if (item?.output == null || item.output === "") {
            return "";
          }
          const { lines, collapsed, isCollapsible } = toolOutputLines(item.output);
          const expanded = props.isOutputExpanded?.(item.id) ?? false;
          return (expanded || !isCollapsible ? lines : collapsed).join("\n");
        }}
      </Text>
      <If
        when={(() => {
          const item = toolItem();
          if (item?.output == null || item.output === "") {
            return false;
          }
          return toolOutputLines(item.output).isCollapsible;
        })()}
      >
        <View
          testID={`activity-tool-output-toggle-${initialId}`}
          role="button"
          class="self-start"
          onPress={() => {
            const item = toolItem();
            if (item != null) {
              props.onToggleOutput?.(item.id);
            }
          }}
        >
          <Text class="font-mono text-[11px] leading-[16px] text-accent">
            {() => {
              const item = toolItem();
              if (item?.output == null) {
                return "";
              }
              const { lines } = toolOutputLines(item.output);
              const expanded = props.isOutputExpanded?.(item.id) ?? false;
              return expanded
                ? "Show less"
                : `Show all (${lines.length} lines)`;
            }}
          </Text>
        </View>
      </If>
    </View>
  );
}

function PlanRow(props: { readonly item: () => TranscriptItem }) {
  return (
    <View class="gap-0.5">
      <Text class="font-mono text-[12px] leading-[18px] text-term-dim">Plan</Text>
      <Each
        of={(() => {
          const item = props.item();
          return item.type === "plan" ? item.entries : [];
        })()}
      >
        {(entry) => (
          <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
            [{entry().status}] {entry().content}
          </Text>
        )}
      </Each>
    </View>
  );
}

/**
 * Badge remounts when status changes (Badge reads props once at create).
 */
function ToolStatusBadge(props: {
  readonly status: () => ToolCallStatus;
  readonly callId: () => string;
}) {
  return (
    <>
      <If when={props.status() === "pending"}>
        <Badge
          status={toolStatusKind("pending")}
          label={toolStatusLabel("pending")}
          testID={`activity-tool-status-${props.callId()}`}
        />
      </If>
      <If when={props.status() === "in_progress"}>
        <Badge
          status={toolStatusKind("in_progress")}
          label={toolStatusLabel("in_progress")}
          testID={`activity-tool-status-${props.callId()}`}
        />
      </If>
      <If when={props.status() === "completed"}>
        <Badge
          status={toolStatusKind("completed")}
          label={toolStatusLabel("completed")}
          testID={`activity-tool-status-${props.callId()}`}
        />
      </If>
      <If when={props.status() === "failed"}>
        <Badge
          status={toolStatusKind("failed")}
          label={toolStatusLabel("failed")}
          testID={`activity-tool-status-${props.callId()}`}
        />
      </If>
    </>
  );
}

function DimText(props: { readonly text: string }) {
  return (
    <Text class="font-mono text-[12px] leading-[18px] text-term-dim">{props.text}</Text>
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
