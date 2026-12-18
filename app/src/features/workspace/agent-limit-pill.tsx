import { Text, View } from "nsh";
import type { LimitState } from "../../generated";
import { Icon } from "../../ui";
import { limitPillDetail, limitPillLabel } from "./limit-copy";

export type AgentLimitPillProps = {
  readonly limit: LimitState;
  readonly nowMs?: number;
};

/**
 * Header status pill + faint detail while waiting on a provider limit.
 */
export function AgentLimitPill(props: AgentLimitPillProps) {
  return (
    <>
      <View
        testID="workspace-detail-status"
        class="flex-row items-center gap-1 self-start rounded-(--radius-pill) h-(--status-h) pl-1.5 pr-2 text-s-idle bg-s-idle-bg"
      >
        <Icon name="clock" size={12} color="s-idle" decorative />
        <Text class="text-[11.5px] font-medium text-s-idle">
          {limitPillLabel(props.limit)}
        </Text>
      </View>
      <Text
        testID="workspace-detail-limit-detail"
        class="text-[12px] leading-[16px] text-fg-3"
      >
        {limitPillDetail(props.limit, props.nowMs ?? Date.now())}
      </Text>
    </>
  );
}
