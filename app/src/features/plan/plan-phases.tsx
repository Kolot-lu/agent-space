import { Scroll, Text, View } from "nsh";
import type { PhaseView } from "../../generated";
import { EmptyState, Panel, StatusPill } from "../../ui";
import { formatForecast } from "./plan-forecast";
import { PlanPhaseRow } from "./plan-phase-row";
import { planStatusKind, planStatusLabel } from "./plan-status";
import type { PlanController } from "./plan-controller";

export type PlanPhasesProps = {
  readonly controller: PlanController;
};

/**
 * Phases tab: product forecast, ordered phase rows, expand to tasks.
 */
export function PlanPhases(props: PlanPhasesProps) {
  const overview = () => props.controller.overview();
  const phases = () => props.controller.phases();
  const product = () => overview()?.product;
  const percent = () => Math.round(product()?.percent ?? 0);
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
                  expanded={props.controller.phaseExpanded(view().phase.id)}
                  detail={props.controller.phaseDetail(view().phase.id)}
                  loading={props.controller.phaseLoading(view().phase.id)}
                  error={props.controller.phaseError(view().phase.id)}
                  onToggle={() => {
                    void props.controller.togglePhase(view().phase.id);
                  }}
                />
              )}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}
