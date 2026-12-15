import { Text, View } from "nsh";
import type { ToolCallStatus } from "../../generated";
import { Badge, type StatusKind } from "../../ui";
import { toolStatusLabel, type TranscriptItem } from "./transcript";

/**
 * One activity timeline row. Reads `item()` on every paint so List recycling
 * never shows another row's content, and streaming text / tool status update
 * in place.
 */
export function ActivityRow(props: { readonly item: () => TranscriptItem }) {
  return (
    <View
      testID={`activity-row-${props.item().id}`}
      class="py-0.5 gap-1 min-w-0"
    >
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
        <ToolRow item={props.item} />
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
        <View class="py-1 px-1.5 rounded-(--radius) bg-s-perm-bg flex-row items-center gap-2">
          <Badge status="permission" label="Permission" />
          <Text class="font-mono text-[12px] leading-[18px] text-s-perm">
            {() => {
              const item = props.item();
              return item.type === "permission" ? item.requestId : "";
            }}
          </Text>
        </View>
      </If>
    </View>
  );
}

function ToolRow(props: { readonly item: () => TranscriptItem }) {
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
        <Text class="font-mono text-[11px] leading-[16px] text-term-dim">
          {() => {
            const item = props.item();
            return item.type === "tool" ? (item.output ?? "") : "";
          }}
        </Text>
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
