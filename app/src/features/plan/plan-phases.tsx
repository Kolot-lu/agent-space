import { Scroll, Text, View, computed, effect, untracked } from "nsh";
import type { PhaseView, TaskId } from "../../generated";
import { EmptyState, Panel, StatusPill } from "../../ui";
import { nowSummary, phaseTasks } from "./plan-current";
import type { PlanFolding } from "./plan-folding";
import { formatForecast } from "./plan-forecast";
import { PlanNow } from "./plan-now";
import { PlanPhaseRow } from "./plan-phase-row";
import { planStatusKind, planStatusLabel } from "./plan-status";
import type { PlanController } from "./plan-controller";
import type { PlanWork } from "./plan-work";

export type PlanPhasesProps = {
  readonly controller: PlanController;
  readonly work: PlanWork;
  readonly folding: PlanFolding;
  readonly waiting: number;
  readonly onShowWaiting?: () => void;
  readonly onOpenTask: (task: TaskId) => void;
};

/**
 * Phases tab: where the project is now, product forecast, ordered phase rows with tasks.
 */
export function PlanPhases(props: PlanPhasesProps) {
  const overview = () => props.controller.overview();
  const phases = () => props.controller.phases();
  const product = () => overview()?.product;
  const percent = () => Math.round(product()?.percent ?? 0);
  const tasks = () => props.work.tasks() ?? [];
  const now = computed(() =>
    nowSummary(phases(), tasks(), props.work.reports(), props.work.agents()),
  );
  const idle = (): string => {
    if (!tasks().some((task) => task.status.type !== "cancelled")) {
      return "No tasks yet. The coordinator adds them as it plans the work.";
    }
    return phases().every((view) => view.progress.status === "done" || view.progress.status === "empty")
      ? "All phases are done."
      : "No open tasks in the phases.";
  };
  let opened = false;
  effect(() => {
    const phase = now()?.phase.phase.id;
    if (opened || props.work.tasks() == null || phase == null) {
      return;
    }
    opened = true;
    // Written after this run: the effect must not write signals itself.
    queueMicrotask(() => untracked(() => props.folding.openOn(phase)));
  });
  return (
    <View testID="plan-phases" class="flex-1 min-h-0 flex-col">
      <If when={phases().length === 0}>
        <EmptyState
          testID="plan-phases-empty"
          title="No phases yet"
          description="The coordinator adds phases when it plans the project."
        />
      </If>
      <If when={phases().length > 0 && overview() != null}>
        <Scroll class="flex-1 min-h-0">
          <View class="px-5 py-4 gap-2.5 w-full">
            <If when={props.work.tasks() != null}>
              <PlanNow
                now={now()}
                idle={idle()}
                waiting={props.waiting}
                onShowWaiting={props.onShowWaiting}
                onOpenTask={props.onOpenTask}
              />
            </If>
            <Panel testID="plan-product-summary" class="px-3.5 py-3 gap-1.5">
              <View class="flex-row items-center gap-2 flex-wrap">
                <Text class="text-[13px] font-semibold text-foreground">
                  Product
                </Text>
                <StatusPill
                  kind={planStatusKind(product()?.status ?? "empty")}
                  label={planStatusLabel(product()?.status ?? "empty")}
                />
                <Text
                  testID="plan-product-percent"
                  class="text-[12px] text-foreground tabular-nums"
                >
                  {`${percent()}%`}
                </Text>
              </View>
              <Text
                testID="plan-product-forecast"
                class="text-[12px] leading-[16px] text-muted-foreground tabular-nums"
              >
                {formatForecast(overview()?.product_forecast)}
              </Text>
            </Panel>
            <Each of={phases()} key={(view: PhaseView) => view.phase.id}>
              {(view) => (
                <PlanPhaseRow
                  view={view()}
                  expanded={props.folding.expanded(view().phase.id)}
                  tasks={props.work.tasks() == null ? null : phaseTasks(tasks(), view().phase.id)}
                  doneShown={props.folding.doneShown(view().phase.id)}
                  onToggle={() => props.folding.toggle(view().phase.id)}
                  onToggleDone={() => props.folding.toggleDone(view().phase.id)}
                  onOpenTask={props.onOpenTask}
                />
              )}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}
