import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { DaemonClient } from "../../api";
import type { MergeEntryDto, Overlap, Task, TaskId } from "../../generated";
import { Button, Chip, Icon, StatusPill } from "../../ui";
import { TasksQueueOutput } from "./tasks-queue-output";
import { TasksQueueOverlap } from "./tasks-queue-overlap";
import {
  canCancelMerge,
  canRetryMerge,
  queueFailedRun,
  queuePlace,
  queueReason,
  queueStatusKind,
  queueStepChips,
  queueStepLabel,
  queueTaskTitle,
  type QueueStepChip,
} from "./tasks-queue-text";

export type TasksQueueRowProps = {
  readonly client: DaemonClient;
  readonly entry: MergeEntryDto;
  readonly entries: readonly MergeEntryDto[];
  readonly tasks: readonly Task[] | null;
  readonly overlaps: readonly Overlap[];
  readonly selectedId: TaskId | null;
  readonly busy: boolean;
  readonly last: boolean;
  readonly onSelect: (taskId: TaskId) => void;
  readonly onRetry: () => void;
  readonly onCancel: () => void;
};

/**
 * One merge-queue row: place, task, branch, steps, status, and actions.
 */
export function TasksQueueRow(props: TasksQueueRowProps) {
  const title = () => queueTaskTitle(props.entry.task, props.tasks);
  const reason = () => queueReason(props.entry.step);
  const failedRun = () => queueFailedRun(props.entry.step);
  const chips = () => queueStepChips(props.entry.step);
  const selected = () => props.selectedId === props.entry.task;
  const task = () => props.tasks?.find((item) => item.id === props.entry.task);

  return (
    <View
      testID={`tasks-queue-row-${props.entry.id}`}
      class={[
        "px-3 py-2.5 gap-2",
        selected() ? "bg-accent-soft" : "",
        props.last ? "" : "border-b border-border",
      ].join(" ")}
    >
      <NshButton
        testID={`tasks-queue-open-${props.entry.id}`}
        accessibilityLabel={title()}
        selected={selected()}
        onPress={() => props.onSelect(props.entry.task)}
        class="flex-row items-start gap-3 hover:bg-surface-2"
      >
        <Text class="w-6 flex-none text-[13px] leading-[18px] font-semibold text-muted-foreground tabular-nums">
          {String(queuePlace(props.entry, props.entries))}
        </Text>
        <View class="flex-1 min-w-0 gap-0.5">
          <Text class="text-[13px] leading-[18px] font-semibold text-foreground text-left">
            {title()}
          </Text>
          <Text class="font-mono text-[12px] leading-[16px] text-muted-foreground truncate">
            {props.entry.branch}
          </Text>
          <If when={reason() != null}>
            <Text
              testID={`tasks-queue-reason-${props.entry.id}`}
              class="text-[12px] leading-[16px] text-s-fail"
            >
              {reason()}
            </Text>
          </If>
          <TasksQueueOverlap
            testID={`tasks-queue-overlap-${props.entry.id}`}
            taskId={props.entry.task}
            status={task()?.status}
            tasks={props.tasks}
            overlaps={props.overlaps}
          />
        </View>
        <View class="flex-row items-center gap-1 flex-wrap justify-end max-w-[280px]">
          <Each of={chips()} key={(chip: QueueStepChip) => chip.label}>
            {(chip) => (
              <View class="flex-row items-center gap-1">
                <Chip
                  testID={`tasks-queue-step-${props.entry.id}-${chip().label}`}
                  label={chip().label}
                  selected={chip().selected}
                  tone={chip().failed ? "fail" : "default"}
                />
                <If when={chip().label !== "Merge" && chip().label !== "Merged"}>
                  <Icon name="chev-right" size={12} color="muted-foreground" decorative />
                </If>
              </View>
            )}
          </Each>
        </View>
        <StatusPill
          testID={`tasks-queue-status-${props.entry.id}`}
          kind={queueStatusKind(props.entry.step)}
          label={queueStepLabel(props.entry, props.entries)}
        />
      </NshButton>
      <View class="flex-row items-center gap-1.5 pl-9">
        <If when={canRetryMerge(props.entry.step)}>
          <Button
            testID={`tasks-queue-retry-${props.entry.id}`}
            label="Retry"
            size="sm"
            disabled={props.busy}
            onPress={props.onRetry}
          />
        </If>
        <If when={canCancelMerge(props.entry.step)}>
          <Button
            testID={`tasks-queue-cancel-${props.entry.id}`}
            label="Cancel"
            size="sm"
            variant="ghost"
            disabled={props.busy}
            onPress={props.onCancel}
          />
        </If>
        <If when={failedRun()}>
          {(run) => (
            <TasksQueueOutput
              client={props.client}
              run={run()}
              entryId={props.entry.id}
            />
          )}
        </If>
      </View>
    </View>
  );
}
