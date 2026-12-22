import { Text, View } from "nsh";
import type { ToolCallStatus } from "../../generated";
import { Badge, type StatusKind } from "../../ui";
import { copyableMessageText } from "./activity-copy";
import { hasSecretMask, SecretMaskLine } from "../secrets";
import { ActivitySelectable } from "./activity-selectable";
import {
  toolKindLabel,
  toolOutputLines,
  toolStatusLabel,
  type TranscriptItem,
} from "./transcript";

export type ActivityToolRowProps = {
  readonly item: () => TranscriptItem;
  readonly isOutputExpanded?: (itemId: string) => boolean;
  readonly onToggleOutput?: (itemId: string) => void;
};

/**
 * Tool call row: title, kind, status badge, and collapsible output with
 * Show all / Show less.
 */
export function ActivityToolRow(props: ActivityToolRowProps) {
  return (
    <ActivitySelectable
      testID={`activity-tool-${props.item().id}`}
      class="gap-1 min-w-0"
      messageText={() => copyableMessageText(props.item())}
    >
      <View class="gap-1 min-w-0">
        <View class="flex-row items-center gap-2 flex-wrap">
          <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
            {() => {
              const item = props.item();
              return item.type === "tool" ? item.title : "";
            }}
          </Text>
          <Text class="font-mono text-[11px] leading-[16px] text-term-dim select-none">
            {() => {
              const item = props.item();
              return item.type === "tool" ? toolKindLabel(item.toolKind) : "";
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
    </ActivitySelectable>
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
  const shownOutput = (): string => {
    const item = toolItem();
    if (item?.output == null || item.output === "") {
      return "";
    }
    const { lines, collapsed, isCollapsible } = toolOutputLines(item.output);
    const expanded = props.isOutputExpanded?.(item.id) ?? false;
    return (expanded || !isCollapsible ? lines : collapsed).join("\n");
  };
  return (
    <View class="gap-0.5 min-w-0" testID={`activity-tool-output-${initialId}`}>
      <If
        when={(() => {
          const item = toolItem();
          return item?.output != null && hasSecretMask(item.output);
        })()}
        else={
          <Text class="font-mono text-[11px] leading-[16px] text-term-dim">
            {shownOutput}
          </Text>
        }
      >
        <SecretMaskLine
          text={shownOutput}
        />
      </If>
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
          class="self-start select-none"
          onPress={() => {
            const item = toolItem();
            if (item != null) {
              props.onToggleOutput?.(item.id);
            }
          }}
        >
          <Text class="font-mono text-[11px] leading-[16px] text-accent select-none">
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

/**
 * Keeps a stable test id while Badge follows live status props.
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
