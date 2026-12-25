import { Text, View, cleanup, effect, untracked } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { LoadingIndicator, Toast } from "../../ui";
import { RulesActive } from "./rules-active";
import { createRulesBatch } from "./rules-batch";
import { RulesBatchRow } from "./rules-batch-row";
import { createRulesBulk } from "./rules-bulk";
import { RulesChecksView } from "./rules-checks-view";
import {
  createRulesController,
  type RulesController,
} from "./rules-controller";
import { RulesConflicts } from "./rules-conflicts";
import { RulesExportView } from "./rules-export-view";
import { RulesHeader } from "./rules-header";
import { RulesImportView } from "./rules-import-view";
import { RulesInspector } from "./rules-inspector";
import { RulesProposed } from "./rules-proposed";
import { RulesReason } from "./rules-reason";
import { createRulesRestore } from "./rules-restore";
import { RulesSheetView } from "./rules-sheet-view";
import { RulesStale } from "./rules-stale";
import type { ClipboardWrite } from "./rules-import";

export type RulesScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  readonly controller?: RulesController;
  readonly writeClipboard?: ClipboardWrite;
  /** Opens the Feed (where the coordinator answers a triage request). */
  readonly onOpenFeed?: () => void;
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
      writeClipboard: props.writeClipboard,
    });

  effect(() => {
    untracked(() => {
      void controller.reload();
    });
  });

  let alive = true;
  const host = {
    getClient: () => props.client,
    getProjectId: () => props.project.id,
    alive: () => alive,
    refresh: () => controller.reload(),
  };
  const bulk = createRulesBulk({
    ...host,
    proposed: () => controller.proposed(),
    agents: () => controller.agents(),
  });
  const restore = createRulesRestore(host);
  const batch = createRulesBatch({ ...host, batch: () => controller.batch() });

  cleanup(() => {
    alive = false;
    controller.dispose();
  });

  return (
    <View
      testID="rules-screen"
      class="flex-1 min-w-0 min-h-0 flex-col bg-background"
    >
      <RulesHeader controller={controller} />
      <RulesBatchRow batch={controller.batch()} state={batch} nowMs={controller.nowMs()} />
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
            <RulesProposed
              controller={controller}
              bulk={bulk}
              restore={restore}
              onOpenFeed={props.onOpenFeed}
            />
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
      <RulesChecksView controller={controller} />
      <RulesReason controller={controller} />
      <RulesImportView controller={controller} />
      <RulesExportView controller={controller} />
      <If when={controller.toast() != null}>
        <Toast
          testID="rules-toast"
          text={controller.toast() ?? ""}
          onDismiss={controller.hideToast}
        />
      </If>
    </View>
  );
}
