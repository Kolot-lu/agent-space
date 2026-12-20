import { Text, View } from "nsh";
import { Button as NshButton, Collapsible } from "nsh/base";
import type { PhaseDetail, PhaseView, Task } from "../../generated";
import {
  Chip,
  Icon,
  LoadingIndicator,
  Panel,
  ProgressBar,
  StatusPill,
} from "../../ui";
import { taskStatusKind, taskStatusLabel } from "../tasks/task-status-kind";
import { formatForecast } from "./plan-forecast";
import { planPhaseExitText, planPhaseLabel } from "./plan-phase-list";
import { planStatusKind, planStatusLabel } from "./plan-status";

export type PlanPhaseRowProps = {
  readonly view: PhaseView;
  readonly expanded: boolean;
  readonly detail: PhaseDetail | null;
  readonly loading: boolean;
  readonly error: string | null;
  readonly onToggle: () => void;
};

/**
 * One phase: goal, exit, progress, forecast, and its tasks when expanded.
 */
export function PlanPhaseRow(props: PlanPhaseRowProps) {
  const view = () => props.view;
  const percent = () => Math.round(view().progress.percent);
  const exit = () => planPhaseExitText(view());
  return (
    <Panel testID={`plan-phase-row-${view().phase.id}`} class="overflow-hidden">
      <Collapsible
        open={props.expanded}
        reveal
        content={
          <PhaseTasks
            phaseId={view().phase.id}
            detail={props.detail}
            loading={props.loading}
            error={props.error}
          />
        }
      >
        <NshButton
          testID={`plan-phase-toggle-${view().phase.id}`}
          accessibilityLabel={`${planPhaseLabel(view())}, ${planStatusLabel(view().progress.status)}, ${percent()}%`}
          expanded={props.expanded}
          onPress={props.onToggle}
          class="w-full flex-row items-start gap-3.5 px-3.5 py-3 text-left hover:bg-surface-2 active:bg-surface-3"
        >
          <View class="w-5 flex-none items-center pt-0.5">
            <Icon
              name={props.expanded ? "chev-down" : "chev-right"}
              size={12}
              color="fg-3"
              decorative
            />
          </View>
          <View class="flex-[1.4] min-w-0 gap-0.5">
            <Text class="text-[13px] leading-[18px] font-semibold text-foreground">
              {planPhaseLabel(view())}
            </Text>
            <Text class="text-[12px] leading-[16px] text-muted-foreground">
              {`Goal: ${view().phase.goal}`}
            </Text>
          </View>
          <Text class="flex-1 min-w-0 text-[12px] leading-[16px] text-muted-foreground">
            {exit() !== "" ? `Exit: ${exit()}` : "Exit: —"}
          </Text>
          <View class="w-[132px] flex-none gap-1">
            <StatusPill
              kind={planStatusKind(view().progress.status)}
              label={planStatusLabel(view().progress.status)}
            />
            <View class="flex-row items-center gap-1.5">
              <View class="flex-1 min-w-0">
                <ProgressBar
                  value={percent()}
                  tone={view().progress.status === "done" ? "ok" : "default"}
                  accessibilityLabel={`${percent()} percent done`}
                />
              </View>
              <Text class="min-w-[36px] text-right text-[12px] text-foreground tabular-nums">
                {`${percent()}%`}
              </Text>
            </View>
          </View>
          <Text class="flex-[1.3] min-w-[220px] text-[12px] leading-[16px] text-muted-foreground text-right tabular-nums">
            {formatForecast(view().forecast)}
          </Text>
        </NshButton>
      </Collapsible>
    </Panel>
  );
}

function PhaseTasks(props: {
  readonly phaseId: string;
  readonly detail: PhaseDetail | null;
  readonly loading: boolean;
  readonly error: string | null;
}) {
  const tasks = () => props.detail?.tasks ?? [];
  return (
    <View
      testID={`plan-phase-tasks-${props.phaseId}`}
      class="border-t border-border"
    >
      <If when={props.loading && props.detail == null}>
        <View class="px-3.5 py-3">
          <LoadingIndicator
            label="Loading phase tasks"
            testID={`plan-phase-loading-${props.phaseId}`}
          />
        </View>
      </If>
      <If when={props.error != null && props.detail == null}>
        <Text class="px-3.5 py-3 text-[13px] text-destructive">
          {props.error ?? ""}
        </Text>
      </If>
      <If
        when={
          props.detail != null && tasks().length === 0 && props.error == null
        }
      >
        <Text
          testID={`plan-phase-empty-tasks-${props.phaseId}`}
          class="px-3.5 py-3 pl-12 text-[13px] text-muted-foreground"
        >
          No tasks in this phase yet.
        </Text>
      </If>
      <Each of={tasks()} key={(task: Task) => task.id}>
        {(task) => (
          <View
            testID={`plan-phase-task-${task().id}`}
            class="flex-row items-center gap-2.5 px-3.5 py-1.5 pl-12 border-b border-line"
          >
            <Text class="flex-1 min-w-0 text-[13px] text-foreground">
              {task().title}
            </Text>
            <Chip label={task().role} />
            <StatusPill
              kind={taskStatusKind(task().status)}
              label={taskStatusLabel(task().status)}
              class="w-[110px]"
            />
          </View>
        )}
      </Each>
    </View>
  );
}
