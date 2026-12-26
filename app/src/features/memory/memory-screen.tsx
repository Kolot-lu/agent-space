import { Text, View, cleanup } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { Button, LoadingIndicator, loadWhen } from "../../ui";
import {
  createSemanticSearchController,
  type SemanticSearchController,
} from "./controller";
import { IndexStats } from "./index-stats";
import { MemoryAddDialog } from "./memory-add-dialog";
import { MemoryDeleteDialog } from "./memory-delete-dialog";
import { MemoryInspector } from "./memory-inspector";
import { MemoryResults } from "./memory-results";
import { MemorySearchBar } from "./memory-search-bar";
import {
  createRecordsController,
  type RecordsController,
} from "./records-controller";
import { SemanticCard } from "./semantic-card";
import { SemanticConfirmHost } from "./semantic-confirm-host";

export type MemoryScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  /** Injected controller for tests and screenshots. */
  readonly controller?: SemanticSearchController;
  /** Injected records controller for tests and screenshots. */
  readonly records?: RecordsController;
};

/**
 * Project Memory: index stats, semantic search, records and inspector.
 */
export function MemoryScreen(props: MemoryScreenProps) {
  const controller =
    props.controller ??
    createSemanticSearchController({
      getClient: () => props.client,
      getProjectId: () => props.project.id,
    });
  const records =
    props.records ??
    createRecordsController({
      getClient: () => props.client,
      getProjectId: () => props.project.id,
    });

  loadWhen(
    () => props.client,
    () => Promise.all([controller.reload(), records.reload()]),
  );

  cleanup(() => {
    controller.dispose();
    records.dispose();
  });

  return (
    <View
      testID="memory-screen"
      class="flex-1 min-w-0 flex-col bg-background"
    >
      <View class="px-5 pt-[18px] pb-3 gap-3 flex-none">
        <View class="flex-row items-start gap-2.5 flex-wrap">
          <View class="flex-1 min-w-[240px] gap-0.5">
            <Text
              testID="memory-title"
              class="text-[20px] leading-[26px] font-semibold text-foreground"
            >
              Memory
            </Text>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              Project knowledge every agent can search: decisions, facts, known
              issues, module summaries and code symbols.
            </Text>
          </View>
          <Button
            label="Add record"
            icon="plus"
            testID="memory-add"
            onPress={() => records.openAdd()}
          />
        </View>

        <If when={controller.loading() && controller.memory() == null}>
          <LoadingIndicator label="Loading memory" />
        </If>

        <If when={controller.loadError() != null && controller.memory() == null}>
          <Text testID="memory-load-error" class="text-[13px] text-destructive">
            {controller.loadError() ?? ""}
          </Text>
        </If>

        <If when={controller.memory() != null || !controller.loading()}>
          <IndexStats
            status={controller.memory()}
            kind={controller.kind()}
            nowMs={controller.nowMs()}
          />
          <SemanticCard
            controller={controller}
            projectName={props.project.name}
          />
        </If>

        <MemorySearchBar
          query={records.query()}
          chip={records.chip()}
          counts={records.results()?.counts ?? []}
          onQuery={(value) => records.setQuery(value)}
          onChip={(id) => records.setChip(id)}
        />
      </View>

      <View class="flex-1 min-h-0 flex-row">
        <MemoryResults controller={records} />
        <MemoryInspector controller={records} />
      </View>

      <SemanticConfirmHost controller={controller} />
      <MemoryAddDialog controller={records} />
      <MemoryDeleteDialog controller={records} />
    </View>
  );
}
