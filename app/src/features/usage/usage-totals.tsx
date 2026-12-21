import { Text, View } from "nsh";
import { Panel } from "../../ui";
import { formatTokenAmount } from "../../shell/usage-format";

export type UsageTotalsProps = {
  readonly today: number;
  readonly thisWeek: number;
};

/** Today / This week token totals. */
export function UsageTotals(props: UsageTotalsProps) {
  return (
    <View testID="usage-totals" class="w-full flex-row gap-3">
      <TotalCard
        testID="usage-total-today"
        label="Today"
        value={formatTokenAmount(props.today)}
      />
      <TotalCard
        testID="usage-total-week"
        label="This week"
        value={formatTokenAmount(props.thisWeek)}
      />
    </View>
  );
}

function TotalCard(props: {
  readonly testID: string;
  readonly label: string;
  readonly value: string;
}) {
  return (
    <Panel class="flex-1 p-3.5 gap-1">
      <Text class="text-[12px] text-muted-foreground">{props.label}</Text>
      <Text
        testID={props.testID}
        class="text-[15px] font-semibold text-foreground tabular-nums"
      >
        {props.value}
      </Text>
    </Panel>
  );
}
