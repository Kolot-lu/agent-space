import { Text, View, cleanup, effect, untracked } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { LoadingIndicator } from "../../ui";
import { RulesActive } from "./rules-active";
import {
  createRulesController,
  type RulesController,
} from "./rules-controller";
import { RulesConflicts } from "./rules-conflicts";
import { RulesHeader } from "./rules-header";
import { RulesInspector } from "./rules-inspector";
import { RulesProposed } from "./rules-proposed";
import { RulesReason } from "./rules-reason";
import { RulesSheetView } from "./rules-sheet-view";
import { RulesStale } from "./rules-stale";

export type RulesScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  readonly controller?: RulesController;
};

/**
 * Project Rules: agreements agents follow, proposals, conflicts and stale rows.
 */
export function RulesScreen(props: RulesScreenProps) {
  const controller =
    props.controller ??
    createRulesController({
      getClient: () => props.client,
      getProjectId: () => props.project.id,
    });

  effect(() => {
    untracked(() => {
      void controller.reload();
    });
  });

  cleanup(() => {
    controller.dispose();
  });

  return (
    <View
      testID="rules-screen"
      class="flex-1 min-w-0 min-h-0 flex-col bg-background"
    >
      <RulesHeader controller={controller} />
      <If when={controller.loading() && controller.active().length === 0}>
        <View class="px-5 py-8">
          <LoadingIndicator label="Loading rules" testID="rules-loading" />
        </View>
      </If>
      <If
        when={
          controller.loadError() != null && controller.active().length === 0
        }
      >
        <Text
          testID="rules-load-error"
          class="px-5 py-4 text-[13px] text-destructive"
        >
          {controller.loadError() ?? ""}
        </Text>
      </If>
      <If when={controller.actionError() != null}>
        <Text
          testID="rules-action-error"
          class="px-5 pb-2 text-[13px] text-destructive"
        >
          {controller.actionError() ?? ""}
        </Text>
      </If>
      <View class="flex-1 min-h-0 flex-row">
        <View class="flex-1 min-w-0 min-h-0">
          <If when={controller.tab() === "active"}>
            <RulesActive controller={controller} />
          </If>
          <If when={controller.tab() === "proposed"}>
            <RulesProposed controller={controller} />
          </If>
          <If when={controller.tab() === "conflicts"}>
            <RulesConflicts controller={controller} />
          </If>
          <If when={controller.tab() === "stale"}>
            <RulesStale controller={controller} />
          </If>
        </View>
        <If when={controller.tab() === "active" && !controller.catalogEmpty()}>
          <RulesInspector controller={controller} />
        </If>
      </View>
      <RulesSheetView controller={controller} />
      <RulesReason controller={controller} />
    </View>
  );
}
