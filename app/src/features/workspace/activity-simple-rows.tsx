import { Text, View } from "nsh";
import { copyableMessageText } from "./activity-copy";
import { ActivitySelectable } from "./activity-selectable";
import type { TranscriptItem } from "./transcript";

export type ActivityItemProps = {
  readonly item: () => TranscriptItem;
};

function MonoSelectable(props: {
  readonly testID: string;
  readonly item: () => TranscriptItem;
  readonly textClass: string;
  readonly class?: string;
  readonly text: () => string;
}) {
  return (
    <ActivitySelectable
      testID={props.testID}
      class={props.class}
      messageText={() => copyableMessageText(props.item())}
    >
      <Text class={props.textClass}>{props.text}</Text>
    </ActivitySelectable>
  );
}

/** User message bubble (right-aligned). */
export function ActivityUserRow(props: ActivityItemProps) {
  return (
    <View class="items-end pl-10">
      <MonoSelectable
        testID={`activity-user-${props.item().id}`}
        item={props.item}
        textClass="font-mono text-[12px] leading-[18px] text-term-fg"
        class="max-w-full rounded-[10px] border border-border bg-surface-2 px-3 py-2.5"
        text={() => {
          const item = props.item();
          return item.type === "user" ? item.text : "";
        }}
      />
    </View>
  );
}

/** Dim thought / reasoning line. */
export function ActivityThoughtRow(props: ActivityItemProps) {
  return (
    <MonoSelectable
      testID={`activity-thought-${props.item().id}`}
      item={props.item}
      textClass="font-mono text-[12px] leading-[18px] text-term-dim"
      text={() => {
        const item = props.item();
        return item.type === "thought" ? item.text : "";
      }}
    />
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
    <MonoSelectable
      testID={`activity-error-${props.item().id}`}
      item={props.item}
      textClass="font-mono text-[12px] leading-[18px] text-s-fail"
      text={() => {
        const item = props.item();
        return item.type === "error" ? item.message : "";
      }}
    />
  );
}

/** Agent exited marker with optional exit code. */
export function ActivityExitedRow(props: ActivityItemProps) {
  return (
    <MonoSelectable
      testID={`activity-exited-${props.item().id}`}
      item={props.item}
      textClass="font-mono text-[12px] leading-[18px] text-term-dim"
      text={() => {
        const item = props.item();
        if (item.type !== "exited") {
          return "";
        }
        return item.exitCode != null ? `Exited · ${item.exitCode}` : "Exited";
      }}
    />
  );
}

/** Pending permission request highlight. */
export function ActivityPermissionRow(props: ActivityItemProps) {
  return (
    <MonoSelectable
      testID={`activity-permission-${props.item().id}`}
      item={props.item}
      textClass="font-mono text-[12px] leading-[18px] text-s-perm"
      class="py-1 px-1.5 rounded-(--radius) bg-s-perm-bg"
      text={() => {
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
    />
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
