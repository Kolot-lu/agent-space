import { Text, View } from "nsh";
import type { ModelStatsRowDto, ProviderInfo } from "../../generated";
import {
  Button,
  EmptyState,
  Panel,
  ProgressBar,
  ProviderModelChip,
  displayNameOf,
} from "../../ui";
import {
  STATS_COLUMNS,
  STATS_EMPTY,
  activeCellLabel,
  firstPassLabel,
  firstPassWarns,
  reworkLabel,
  sortHeaderLabel,
  statsRowKey,
  tokensCellLabel,
  type StatsSort,
  type StatsSortKey,
} from "./stats-copy";

export type StatsTableProps = {
  readonly rows: readonly ModelStatsRowDto[];
  readonly providers: readonly ProviderInfo[];
  readonly sort: StatsSort | null;
  readonly onSort: (key: StatsSortKey) => void;
};

/** Sortable model-stats table. */
export function StatsTable(props: StatsTableProps) {
  return (
    <View testID="stats-table" class="w-full">
      <If when={props.rows.length === 0}>
        <EmptyState testID="stats-empty" title={STATS_EMPTY} />
      </If>
      <If when={props.rows.length > 0}>
        <Panel class="overflow-hidden">
          <StatsHeader sort={props.sort} onSort={props.onSort} />
          <Each of={props.rows} key={(row: ModelStatsRowDto) => statsRowKey(row)}>
            {(row) => (
              <StatsRow row={row} providers={props.providers} />
            )}
          </Each>
        </Panel>
      </If>
    </View>
  );
}

function StatsHeader(props: {
  readonly sort: StatsSort | null;
  readonly onSort: (key: StatsSortKey) => void;
}) {
  return (
    <View class="flex-row items-center px-3.5 py-2 border-b border-border gap-2">
      <Each of={STATS_COLUMNS} key={(column) => column.key}>
        {(column) => (
          <View class={`${column().width} min-w-0`}>
            <Button
              label={sortHeaderLabel(column().label, column().key, props.sort)}
              size="sm"
              variant="ghost"
              testID={`stats-sort-${column().key}`}
              accessibilityLabel={`Sort by ${column().label}`}
              onPress={() => props.onSort(column().key)}
              class="justify-start px-0"
            />
          </View>
        )}
      </Each>
    </View>
  );
}

function StatsRow(props: {
  readonly row: () => ModelStatsRowDto;
  readonly providers: readonly ProviderInfo[];
}) {
  const warn = () => firstPassWarns(props.row().first_pass_percent);
  return (
    <View
      testID={`stats-row-${statsRowKey(props.row())}`}
      class="flex-row items-center px-3.5 py-2 border-b border-border gap-2"
    >
      <View class="flex-[1.6] min-w-0">
        <ProviderModelChip
          provider={props.row().provider}
          displayName={displayNameOf(props.row().provider, props.providers)}
          model={props.row().model}
        />
      </View>
      <Text class="w-[88px] text-[13px] text-foreground">{props.row().role}</Text>
      <Text class="w-[56px] text-[13px] text-foreground tabular-nums">
        {String(props.row().tasks)}
      </Text>
      <View class="w-[148px] flex-row items-center gap-1.5">
        <View class="flex-1">
          <ProgressBar
            value={props.row().first_pass_percent}
            tone={warn() ? "warn" : "ok"}
            testID={`stats-pass-${statsRowKey(props.row())}`}
            accessibilityLabel={`First-pass accept ${firstPassLabel(props.row().first_pass_percent)}`}
          />
        </View>
        <Text
          testID={`stats-pass-label-${statsRowKey(props.row())}`}
          class={
            warn()
              ? "w-[40px] text-[12px] text-s-wait tabular-nums"
              : "w-[40px] text-[12px] text-foreground tabular-nums"
          }
        >
          {firstPassLabel(props.row().first_pass_percent)}
        </Text>
      </View>
      <Text class="w-[64px] text-[13px] text-foreground tabular-nums">
        {reworkLabel(props.row().rework_avg)}
      </Text>
      <Text
        testID={`stats-active-${statsRowKey(props.row())}`}
        class="flex-1 text-[12px] text-foreground tabular-nums"
      >
        {activeCellLabel(props.row())}
      </Text>
      <Text class="w-[96px] text-[13px] text-foreground tabular-nums">
        {tokensCellLabel(props.row())}
      </Text>
    </View>
  );
}
