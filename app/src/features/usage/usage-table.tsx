import { Text, View } from "nsh";
import type { UsageGroupDto, UsageRowDto, UsageWindowDto } from "../../generated";
import { EmptyState, Panel, ProgressBar, SegmentedControl, SelectField } from "../../ui";
import { formatTokenCount } from "../workspace/token-format";
import {
  GROUP_OPTIONS,
  USAGE_EMPTY_TABLE,
  WINDOW_OPTIONS,
  sortUsageRows,
  usageRowTokens,
  usageTableHeading,
} from "./usage-copy";

export type UsageTableProps = {
  readonly group: UsageGroupDto;
  readonly window: UsageWindowDto;
  readonly rows: readonly UsageRowDto[];
  readonly onGroup: (group: UsageGroupDto) => void;
  readonly onWindow: (window: UsageWindowDto) => void;
};

/** Group-by table: Name · Tokens · Share. No cost column. */
export function UsageTable(props: UsageTableProps) {
  return (
    <View testID="usage-table" class="w-full gap-2">
      <Text class="text-[15px] font-semibold text-foreground">
        {usageTableHeading(props.window)}
      </Text>
      <View class="flex-row items-end gap-2 flex-wrap">
        <SegmentedControl
          testID="usage-group"
          accessibilityLabel="Group by"
          options={[...GROUP_OPTIONS]}
          value={props.group}
          onChange={props.onGroup}
        />
        <View class="w-[168px] shrink-0">
          <SelectField
            testID="usage-window"
            label="Window"
            value={props.window}
            options={[...WINDOW_OPTIONS]}
            onChange={(value) => props.onWindow(value as UsageWindowDto)}
          />
        </View>
      </View>
      <If when={props.rows.length === 0}>
        <EmptyState testID="usage-table-empty" title={USAGE_EMPTY_TABLE} />
      </If>
      <If when={props.rows.length > 0}>
        <Panel class="overflow-hidden">
          <View class="flex-row px-3.5 py-2 border-b border-border">
            <Text class="flex-[1.5] text-[12px] text-muted-foreground">Name</Text>
            <Text class="w-[88px] text-[12px] text-muted-foreground">Tokens</Text>
            <Text class="flex-1 text-[12px] text-muted-foreground">Share</Text>
          </View>
          <Each of={sortUsageRows(props.rows)} key={(row: UsageRowDto) => row.key}>
            {(row) => <UsageTableRow row={row} />}
          </Each>
        </Panel>
      </If>
    </View>
  );
}

function UsageTableRow(props: { readonly row: () => UsageRowDto }) {
  const tokens = () => usageRowTokens(props.row());
  return (
    <View
      testID={`usage-row-${props.row().key}`}
      class="flex-row items-center px-3.5 py-2 border-b border-border"
    >
      <Text class="flex-[1.5] text-[13px] text-foreground">
        {props.row().label}
      </Text>
      <Text class="w-[88px] text-[13px] text-foreground tabular-nums">
        {formatTokenCount(tokens())}
      </Text>
      <View class="flex-1 flex-row items-center gap-1.5">
        <View class="flex-1">
          <ProgressBar
            value={props.row().share_percent}
            testID={`usage-share-${props.row().key}`}
          />
        </View>
        <Text class="w-[40px] text-[12px] text-foreground tabular-nums">
          {`${Math.round(props.row().share_percent)}%`}
        </Text>
      </View>
    </View>
  );
}
