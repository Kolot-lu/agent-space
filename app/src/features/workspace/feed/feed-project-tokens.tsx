import { Text, View } from "nsh";
import type { Agent } from "../../../generated";
import { formatTokenCount, projectTokens } from "../token-format";

export type FeedProjectTokensProps = {
  readonly agents: readonly Agent[];
};

/**
 * Lifetime token total for every agent in the project.
 * Reads `agents` in JSX so `agent_saved` updates stay live.
 */
function tokenTotalLabel(total: number): string {
  if (!Number.isFinite(total) || total <= 0) {
    return "—";
  }
  return formatTokenCount(total);
}

export function FeedProjectTokens(props: FeedProjectTokensProps) {
  return (
    <View
      testID="feed-project-tokens"
      class="flex-none pt-3 mt-3 border-t border-border gap-0.5"
    >
      <Text class="text-[11px] font-semibold text-fg-3">
        Tokens (all agents)
      </Text>
      <Text class="text-[13px] leading-[18px] font-semibold text-foreground tabular-nums">
        {tokenTotalLabel(projectTokens(props.agents))}
      </Text>
      <If when={projectTokens(props.agents) <= 0}>
        <Text class="text-[11px] leading-[14px] text-fg-3">
          Agents have not reported token usage yet.
        </Text>
      </If>
    </View>
  );
}
