import { Scroll, Text, View } from "nsh";
import type { MemoryHit } from "../../api";
import { EmptyState, LoadingIndicator, Panel } from "../../ui";
import { MemoryHitRow } from "./memory-hit-row";
import { hitKey } from "./record-kinds";
import type { RecordsController } from "./records-controller";

export type MemoryResultsProps = {
  readonly controller: RecordsController;
};

/**
 * Result list with empty states for no matches and no records yet.
 */
export function MemoryResults(props: MemoryResultsProps) {
  const controller = props.controller;
  const hits = () => controller.hits();
  const browsing = () => controller.query().trim() === "";
  const ready = () => controller.results() != null;

  return (
    <View testID="memory-results" class="flex-1 min-w-0 min-h-0 px-5 pb-5">
      <If when={controller.searchError() != null}>
        <Text testID="memory-search-error" class="text-[13px] text-destructive pb-2">
          {controller.searchError() ?? ""}
        </Text>
      </If>
      <If when={!ready() && controller.searching()}>
        <LoadingIndicator label="Searching memory" />
      </If>
      <If when={ready() && hits().length === 0 && browsing()}>
        <EmptyState
          testID="memory-empty-records"
          title="No records yet"
          description="Add a decision, fact or known issue for search."
        />
      </If>
      <If when={ready() && hits().length === 0 && !browsing()}>
        <EmptyState
          testID="memory-empty-results"
          title="No results"
          description="Try a different search or type filter."
        />
      </If>
      <If when={hits().length > 0}>
        <Panel class="max-h-full overflow-hidden">
          <Scroll class="max-h-full">
            <Each of={[...hits()]} key={(hit: MemoryHit) => hitKey(hit)}>
              {(hit) => (
                <MemoryHitRow
                  hit={hit()}
                  selected={controller.selectedKey() === hitKey(hit())}
                  onPress={() => void controller.selectHit(hit())}
                />
              )}
            </Each>
          </Scroll>
        </Panel>
      </If>
    </View>
  );
}
