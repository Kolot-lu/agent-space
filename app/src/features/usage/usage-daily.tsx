import { Text, View } from "nsh";
import type { DailyTokensDto } from "../../generated";
import { Panel } from "../../ui";
import { formatTokenCount } from "../workspace/token-format";
import { dayLabel } from "./usage-copy";

export type UsageDailyProps = {
  readonly days: readonly DailyTokensDto[];
};

/** Last seven local days, oldest first. */
export function UsageDaily(props: UsageDailyProps) {
  const peak = () =>
    Math.max(1, ...props.days.map((day) => day.total));
  return (
    <Panel testID="usage-daily" class="w-full p-3.5 gap-2">
      <Text class="text-[12px] text-muted-foreground">Tokens per day</Text>
      <View
        class="w-full flex-row items-end gap-2.5 h-[120px]"
        accessibilityLabel="Tokens per day"
      >
        <Each of={[...props.days]} key={(day: DailyTokensDto) => day.day}>
          {(day) => (
            <View class="flex-1 items-center justify-end gap-1 h-full">
              <Text class="text-[11px] text-muted-foreground tabular-nums">
                {formatTokenCount(day().total)}
              </Text>
              <View class="w-full flex-1 justify-end">
                <View
                  testID={`usage-daily-bar-${day().day}`}
                  class="w-full bg-primary rounded-t-(--radius-sm)"
                  style={{
                    height: `${Math.round((day().total / peak()) * 100)}%`,
                  }}
                />
              </View>
            </View>
          )}
        </Each>
      </View>
      <View class="w-full flex-row gap-2.5">
        <Each of={[...props.days]} key={(day: DailyTokensDto) => `label-${day.day}`}>
          {(day) => (
            <Text class="flex-1 text-center text-[11px] text-muted-foreground">
              {dayLabel(day().day)}
            </Text>
          )}
        </Each>
      </View>
    </Panel>
  );
}
