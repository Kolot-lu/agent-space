import { Text, View } from "nsh";
import { Button as NshButton, Collapsible } from "nsh/base";
import type { PhaseView, Task, TaskId } from "../../generated";
import {
  Chip,
  Icon,
  LoadingIndicator,
  Panel,
  ProgressBar,
  StatusPill,
} from "../../ui";
import { taskStatusKind, taskStatusLabel } from "../tasks/task-status-kind";
import type { PhaseTasks as Grouped } from "./plan-current";
import { formatForecast } from "./plan-forecast";
import { planPhaseExitText, planPhaseLabel } from "./plan-phase-list";
import { planStatusKind, planStatusLabel } from "./plan-status";

export type PlanPhaseRowProps = {
  readonly view: PhaseView;
  readonly expanded: boolean;
  /** `null` until the tasks are read. */
  readonly tasks: Grouped | null;
  readonly doneShown: boolean;
  readonly onToggle: () => void;
  readonly onToggleDone: () => void;
  readonly onOpenTask: (task: TaskId) => void;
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
            tasks={props.tasks}
            doneShown={props.doneShown}
            onToggleDone={props.onToggleDone}
            onOpenTask={props.onOpenTask}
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

const ROW =
  "w-full flex-row items-center gap-2.5 px-3.5 py-1.5 pl-12 border-b border-line text-left hover:bg-surface-2 active:bg-surface-3 focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-ring";

function PhaseTasks(props: {
  readonly phaseId: string;
  readonly tasks: Grouped | null;
  readonly doneShown: boolean;
  readonly onToggleDone: () => void;
  readonly onOpenTask: (task: TaskId) => void;
}) {
  const open = () => props.tasks?.open ?? [];
  const done = () => props.tasks?.done ?? [];
  return (
    <View
      testID={`plan-phase-tasks-${props.phaseId}`}
      class="border-t border-border"
    >
      <If when={props.tasks == null}>
        <View class="px-3.5 py-3">
          <LoadingIndicator
            label="Loading phase tasks"
            testID={`plan-phase-loading-${props.phaseId}`}
          />
        </View>
      </If>
      <If when={props.tasks != null && open().length === 0 && done().length === 0}>
        <Text
          testID={`plan-phase-empty-tasks-${props.phaseId}`}
          class="px-3.5 py-3 pl-12 text-[13px] text-muted-foreground"
        >
          No tasks in this phase yet.
        </Text>
      </If>
      <Each of={open()} key={(task: Task) => task.id}>
        {(task) => <TaskRow task={task()} onOpen={props.onOpenTask} />}
      </Each>
      <If when={done().length > 0}>
        <NshButton
          testID={`plan-phase-done-${props.phaseId}`}
          accessibilityLabel={`Done: ${done().length}`}
          expanded={props.doneShown}
          onPress={props.onToggleDone}
          class={ROW}
        >
          <Icon name={props.doneShown ? "chev-down" : "chev-right"} size={12} color="fg-3" decorative />
          <Text class="flex-1 min-w-0 text-[13px] text-muted-foreground">
            {`Done: ${done().length}`}
          </Text>
        </NshButton>
      </If>
      <Each of={props.doneShown ? done() : []} key={(task: Task) => task.id}>
        {(task) => <TaskRow task={task()} onOpen={props.onOpenTask} />}
      </Each>
    </View>
  );
}

function TaskRow(props: { readonly task: Task; readonly onOpen: (task: TaskId) => void }) {
  return (
    <NshButton
      testID={`plan-phase-task-${props.task.id}`}
      accessibilityLabel={`${props.task.title}, ${taskStatusLabel(props.task.status)}`}
      onPress={() => props.onOpen(props.task.id)}
      class={ROW}
    >
      <Text class="flex-1 min-w-0 text-[13px] text-foreground">{props.task.title}</Text>
      <Chip label={props.task.role} />
      <StatusPill
        kind={taskStatusKind(props.task.status)}
        label={taskStatusLabel(props.task.status)}
        class="w-[110px]"
      />
    </NshButton>
  );
}
