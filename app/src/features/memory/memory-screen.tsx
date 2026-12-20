import { Text, View, cleanup, effect } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { LoadingIndicator } from "../../ui";
import {
  createSemanticSearchController,
  type SemanticSearchController,
} from "./controller";
import { IndexStats } from "./index-stats";
import { SemanticCard } from "./semantic-card";
import { SemanticConfirmHost } from "./semantic-confirm-host";

export type MemoryScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  /** Injected controller for tests and screenshots. */
  readonly controller?: SemanticSearchController;
};

/**
 * Project Memory: index stats and the semantic-search card.
 */
export function MemoryScreen(props: MemoryScreenProps) {
  const controller =
    props.controller ??
    createSemanticSearchController({
      getClient: () => props.client,
      getProjectId: () => props.project.id,
    });

  effect(() => {
    void controller.reload();
  });

  cleanup(() => {
    controller.dispose();
  });

  return (
    <View
      testID="memory-screen"
      class="flex-1 min-w-0 flex-col bg-background"
    >
      <View class="px-5 pt-[18px] pb-3 gap-3 flex-none">
        <View class="gap-0.5">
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
      </View>

      <SemanticConfirmHost controller={controller} />
    </View>
  );
}
