import { Text, View } from "nsh";
import { Button as NshButton, Tooltip } from "nsh/base";
import type { LimitState } from "../generated";
import { Icon } from "../ui";
import {
  limitChipLabel,
  limitChipTooltip,
} from "../features/workspace/limit-copy";

export type TopBarLimitsProps = {
  readonly limits: readonly LimitState[];
  readonly nowMs?: number;
  readonly onPressProvider?: (provider: string) => void;
};

/**
 * Amber provider-limit chips (one per active provider).
 */
export function TopBarLimits(props: TopBarLimitsProps) {
  return (
    <If when={props.limits.length > 0}>
      <View
        testID="top-bar-limits"
        class="flex-row items-center gap-1.5 flex-wrap"
      >
        <Each of={props.limits} key={(limit: LimitState) => limit.provider}>
          {(limit) => (
            <NshButton
              testID={`top-bar-limit-${limit().provider}`}
              accessibilityLabel={limitChipLabel(limit())}
              onPress={() => props.onPressProvider?.(limit().provider)}
              class="flex-row items-center gap-1 h-(--control-h-sm) px-2 rounded-(--radius-sm) border border-s-wait bg-s-wait-bg"
              tooltip={
                <Tooltip
                  placement="bottom"
                  class="rounded-(--radius-sm) bg-popover px-2 py-1 border border-border shadow-sm max-w-[320px]"
                >
                  <Text class="text-[12px] text-popover-foreground">
                    {limitChipTooltip(limit(), props.nowMs ?? Date.now())}
                  </Text>
                </Tooltip>
              }
            >
              <Icon name="clock" size={12} color="s-wait" decorative />
              <Text class="text-[12px] text-s-wait">
                {limitChipLabel(limit())}
              </Text>
            </NshButton>
          )}
        </Each>
      </View>
    </If>
  );
}
