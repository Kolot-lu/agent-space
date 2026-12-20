import { Text, View } from "nsh";
import type { MemoryStatus } from "../../generated";
import { formatCount, formatRelativeTime } from "./format";
import { searchModeLabel, type SemanticCardKind } from "./semantic-state";

export type IndexStatsProps = {
  readonly status: MemoryStatus | null;
  readonly kind: SemanticCardKind;
  readonly nowMs: number;
};

/**
 * Index stats line: files, symbols, records, last indexed, search mode.
 */
export function IndexStats(props: IndexStatsProps) {
  const status = () => props.status;
  const lastIndexed = () => {
    const at = status()?.last_indexed_at;
    if (at == null) {
      return "never";
    }
    return formatRelativeTime(at, props.nowMs);
  };
  return (
    <View
      testID="memory-index-stats"
      accessibilityLabel="Project index"
      class="flex-row flex-wrap items-baseline gap-x-[18px] gap-y-1"
    >
      <Stat label="Files" value={formatCount(status()?.files ?? 0)} testID="memory-stat-files" />
      <Stat
        label="Symbols"
        value={formatCount(status()?.symbols ?? 0)}
        testID="memory-stat-symbols"
      />
      <Stat
        label="Records"
        value={formatCount(status()?.records ?? 0)}
        testID="memory-stat-records"
      />
      <Stat label="Last indexed" value={lastIndexed()} testID="memory-stat-indexed" strong={false} />
      <Stat
        label="Search"
        value={searchModeLabel(props.kind)}
        testID="memory-stat-search"
        strong={false}
      />
    </View>
  );
}

function Stat(props: {
  readonly label: string;
  readonly value: string;
  readonly testID: string;
  readonly strong?: boolean;
}) {
  return (
    <View class="flex-row items-baseline gap-[5px]">
      <Text class="text-[12px] leading-[16px] text-muted-foreground">{props.label}</Text>
      <Text
        testID={props.testID}
        class={[
          "text-[12px] leading-[16px] text-foreground tabular-nums",
          props.strong === false ? "" : "font-semibold",
        ].join(" ")}
      >
        {props.value}
      </Text>
    </View>
  );
}
