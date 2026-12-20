import { Text, View } from "nsh";
import type { RecordVersion } from "../../generated";
import { formatRelativeTime } from "../memory";
import { historyHeading } from "./rules-copy";

export type RulesHistoryProps = {
  readonly history: readonly RecordVersion[];
  readonly nowMs: number;
};

/** Version list for the selected rule. */
export function RulesHistory(props: RulesHistoryProps) {
  return (
    <View testID="rules-history" class="gap-2">
      <Each of={[...props.history]} key={(item: RecordVersion) => item.id}>
        {(item, index) => (
          <HistoryEntry
            version={item()}
            current={index() === 0}
            only={props.history.length === 1}
            nowMs={props.nowMs}
          />
        )}
      </Each>
    </View>
  );
}

function HistoryEntry(props: {
  readonly version: RecordVersion;
  readonly current: boolean;
  readonly only: boolean;
  readonly nowMs: number;
}) {
  const tone = props.current ? "text-foreground" : "text-muted-foreground";
  return (
    <View class="gap-0.5 border-l-2 border-border pl-2.5">
      <Text class="text-[11px] leading-[14px] text-fg-3">
        {`${historyHeading(props.version, props.current, props.only)} · ${formatRelativeTime(props.version.created_at, props.nowMs)}`}
      </Text>
      <Text class={`text-[12px] leading-[16px] ${tone}`}>{props.version.body}</Text>
    </View>
  );
}
