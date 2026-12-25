import { Text, View } from "nsh";
import type { ToolCallStatus } from "../../generated";
import { Badge, Icon, type StatusKind } from "../../ui";
import { copyableMessageText } from "./activity-copy";
import { hasSecretMask, SecretMaskLine } from "../secrets";
import { ActivitySelectable } from "./activity-selectable";
import {
  describeTool,
  isBareOk,
  toolOutputLines,
  toolResultToggleLabel,
  toolStatusLabel,
  type ToolCard,
  type TranscriptItem,
} from "./transcript";

export type ActivityToolRowProps = {
  readonly item: () => TranscriptItem;
  readonly isOutputExpanded?: (itemId: string) => boolean;
  readonly onToggleOutput?: (itemId: string) => void;
};

type ToolItem = Extract<TranscriptItem, { type: "tool" }>;

const FAMILY_ICON = {
  run: "terminal",
  read: "file",
  edit: "pencil",
  kas: "wrench",
  mcp: "wrench",
  other: "wrench",
} as const;

/**
 * One card per tool call: icon, readable label, subject (path or command description), edit
 * stats and status in the header; a run's command below it; the result collapsed when long.
 */
export function ActivityToolRow(props: ActivityToolRowProps) {
  const tool = (): ToolItem | null => {
    const item = props.item();
    return item.type === "tool" ? item : null;
  };
  const card = (): ToolCard => {
    const item = tool();
    return item == null ? { family: "other", label: "" } : describeTool(item);
  };
  // Without a description the header carries the command itself, in mono.
  const subjectFont = (): string => (card().subject == null && card().command != null ? "font-mono" : "");
  // A bare "ok" from a kas tool repeats the status pill, so it is not shown.
  const showsOutput = (): boolean => {
    const output = tool()?.output ?? "";
    return output !== "" && !isBareOk(output);
  };
  return (
    <ActivitySelectable
      testID={`activity-tool-${props.item().id}`}
      class="gap-1 min-w-0"
      messageText={() => copyableMessageText(props.item())}
    >
      <View class="rounded-(--radius-panel) border border-line-2 bg-surface min-w-0 overflow-hidden">
        <View class="flex-row items-center gap-2 px-2.5 py-1.5 min-w-0">
          <Icon name={FAMILY_ICON[card().family]} size={12} color="fg-3" decorative />
          <Text class="text-[12px] leading-[18px] font-semibold text-foreground">
            {() => card().label}
          </Text>
          <Text
            testID={`activity-tool-subject-${props.item().id}`}
            class={`flex-1 min-w-0 text-[12px] leading-[18px] text-fg-2 ${subjectFont()}`}
          >
            {() => card().subject ?? card().command ?? ""}
          </Text>
          <If when={card().added != null}>
            <Text class="font-mono text-[11px] leading-[16px] text-add select-none">
              {() => `+${card().added ?? 0}`}
            </Text>
            <Text class="font-mono text-[11px] leading-[16px] text-del select-none">
              {() => `−${card().removed ?? 0}`}
            </Text>
          </If>
          <If when={tool()?.status != null}>
            <ToolStatusBadge
              status={() => tool()?.status ?? "pending"}
              callId={() => tool()?.callId ?? ""}
            />
          </If>
        </View>
        <If when={card().subject != null && card().command != null}>
          <View
            testID={`activity-tool-command-${props.item().id}`}
            class="px-2.5 pb-1.5 min-w-0"
          >
            <Text class="font-mono text-[12px] leading-[18px] text-foreground">
              {() => card().command ?? ""}
            </Text>
          </View>
        </If>
        <If when={showsOutput()}>
          <ToolOutput
            item={props.item}
            isDiff={() => card().family === "edit"}
            alwaysCollapse={() => card().family === "edit" || card().family === "read"}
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
  readonly isDiff: () => boolean;
  /** Read and edit results stay closed until asked for, however short. */
  readonly alwaysCollapse: () => boolean;
  readonly isOutputExpanded?: (itemId: string) => boolean;
  readonly onToggleOutput?: (itemId: string) => void;
}) {
  function toolItem(): ToolItem | null {
    const item = props.item();
    return item.type === "tool" ? item : null;
  }
  const initialId = toolItem()?.id ?? "tool";
  const lines = (): readonly string[] => toolOutputLines(toolItem()?.output ?? "").lines;
  const collapsible = (): boolean =>
    props.alwaysCollapse() || toolOutputLines(toolItem()?.output ?? "").isCollapsible;
  const expanded = (): boolean => {
    const item = toolItem();
    return item != null && (props.isOutputExpanded?.(item.id) ?? false);
  };
  const visible = (): boolean => !collapsible() || expanded();
  return (
    <View
      class="gap-1.5 min-w-0 px-2.5 pb-2"
      testID={`activity-tool-output-${initialId}`}
    >
      <If when={visible() && props.isDiff()}>
        <View class="rounded-[6px] overflow-hidden">
          <Each of={lines()}>
            {(line) => (
              <Text
                class={`px-2.5 font-mono text-[11.5px] leading-[18px] ${diffLineClass(line())}`}
              >
                {line}
              </Text>
            )}
          </Each>
        </View>
      </If>
      <If when={visible() && !props.isDiff()}>
        <View class="rounded-[6px] bg-term-bg px-3 py-2.5">
          <If
            when={hasSecretMask(toolItem()?.output ?? "")}
            else={
              <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
                {() => lines().join("\n")}
              </Text>
            }
          >
            <SecretMaskLine text={() => lines().join("\n")} />
          </If>
        </View>
      </If>
      <If when={collapsible()}>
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
            {() => toolResultToggleLabel(props.isDiff(), expanded(), lines().length)}
          </Text>
        </View>
      </If>
    </View>
  );
}

function diffLineClass(line: string): string {
  if (line.startsWith("+")) {
    return "text-add bg-add-bg";
  }
  return line.startsWith("-") ? "text-del bg-del-bg" : "text-fg-2";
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
