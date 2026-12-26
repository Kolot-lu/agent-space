import { View } from "nsh";
import type { AccountUsageDto, ProviderInfo } from "../../generated";
import { Panel } from "../../ui";
import { UsageProviderCard } from "../../shell/top-bar-usage";
import {
  usageProviderBlocks,
  type ProviderReady,
  type UsageProviderBlock,
} from "../../shell/usage-format";

export type UsageProvidersProps = {
  readonly usage: readonly AccountUsageDto[];
  readonly providers: readonly ProviderInfo[];
  readonly nowMs?: number;
  readonly isReady?: ProviderReady;
};

/** Provider limit cards reused from the usage popover blocks. */
export function UsageProviders(props: UsageProvidersProps) {
  const blocks = () =>
    usageProviderBlocks(
      props.usage,
      props.providers,
      props.nowMs ?? Date.now(),
      props.isReady,
    ).map(withLimitCopy);
  return (
    <View
      testID="usage-providers"
      class="w-full flex-row flex-wrap gap-3"
    >
      <Each of={blocks()} key={(block: UsageProviderBlock) => block.provider}>
        {(block) => (
          <Panel class="w-[48%] flex-none min-w-[240px] p-3.5">
            <UsageProviderCard block={block} />
          </Panel>
        )}
      </Each>
    </View>
  );
}

function withLimitCopy(block: UsageProviderBlock): UsageProviderBlock {
  if (block.empty == null && block.pools.length > 0) {
    return block;
  }
  return { ...block, empty: "limit not reported" };
}
