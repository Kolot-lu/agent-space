import { Text, View } from "nsh";
import { copyableMessageText } from "./activity-copy";
import { ActivitySelectable } from "./activity-selectable";
import type { TranscriptItem } from "./transcript";

export type ActivityItemProps = {
  readonly item: () => TranscriptItem;
};

/** User message bubble (right-aligned). */
export function ActivityUserRow(props: ActivityItemProps) {
  return (
    <View class="items-end pl-10">
      <ActivitySelectable
        testID={`activity-user-${props.item().id}`}
        class="max-w-full rounded-[10px] border border-border bg-surface-2 px-3 py-2.5"
        messageText={() => copyableMessageText(props.item())}
      >
        <Text class="font-mono text-[12px] leading-[18px] text-term-fg">
          {() => {
            const item = props.item();
            return item.type === "user" ? item.text : "";
          }}
        </Text>
      </ActivitySelectable>
    </View>
  );
}

/** Dim thought / reasoning line. */
export function ActivityThoughtRow(props: ActivityItemProps) {
  return (
    <ActivitySelectable
      testID={`activity-thought-${props.item().id}`}
      messageText={() => copyableMessageText(props.item())}
    >
      <Text class="font-mono text-[12px] leading-[18px] text-term-dim">
        {() => {
          const item = props.item();
          return item.type === "thought" ? item.text : "";
        }}
      </Text>
    </ActivitySelectable>
  );
}

/** Agent started marker. */
export function ActivityStartedRow(props: ActivityItemProps) {
  return (
    <ActivitySelectable
      testID={`activity-started-${props.item().id}`}
      messageText={() => copyableMessageText(props.item())}
    >
      <DimText text="Started" />
    </ActivitySelectable>
  );
}

/** Agent error line. */
export function ActivityErrorRow(props: ActivityItemProps) {
  return (
    <ActivitySelectable
      testID={`activity-error-${props.item().id}`}
      messageText={() => copyableMessageText(props.item())}
    >
      <Text class="font-mono text-[12px] leading-[18px] text-s-fail">
        {() => {
          const item = props.item();
          return item.type === "error" ? item.message : "";
        }}
      </Text>
    </ActivitySelectable>
  );
}

/** Agent exited marker with optional exit code. */
export function ActivityExitedRow(props: ActivityItemProps) {
  return (
    <ActivitySelectable
      testID={`activity-exited-${props.item().id}`}
      messageText={() => copyableMessageText(props.item())}
    >
      <Text class="font-mono text-[12px] leading-[18px] text-term-dim">
        {() => {
          const item = props.item();
          if (item.type !== "exited") {
            return "";
          }
          return item.exitCode != null ? `Exited · ${item.exitCode}` : "Exited";
        }}
      </Text>
    </ActivitySelectable>
  );
}

/** Pending permission request highlight. */
export function ActivityPermissionRow(props: ActivityItemProps) {
  return (
    <ActivitySelectable
      testID={`activity-permission-${props.item().id}`}
      class="py-1 px-1.5 rounded-(--radius) bg-s-perm-bg"
      messageText={() => copyableMessageText(props.item())}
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
    </ActivitySelectable>
  );
}

/** Plan entries list. */
export function ActivityPlanRow(props: ActivityItemProps) {
  return (
    <ActivitySelectable
      testID={`activity-plan-${props.item().id}`}
      class="gap-0.5"
      messageText={() => copyableMessageText(props.item())}
    >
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
    </ActivitySelectable>
  );
}

function DimText(props: { readonly text: string }) {
  return (
    <Text class="font-mono text-[12px] leading-[18px] text-term-dim">{props.text}</Text>
  );
}
