import { Text, View } from "nsh";
import { Button as NshButton } from "nsh/base";
import type { Overlap, Task, TaskId } from "../../generated";
import { StatusPill } from "../../ui";
import { TasksQueueOverlap } from "./tasks-queue-overlap";

export type TasksQueueWaitRowProps = {
  readonly task: Task;
  readonly tasks: readonly Task[];
  readonly overlaps: readonly Overlap[];
  readonly place: number;
  readonly selectedId: TaskId | null;
  readonly last: boolean;
  readonly onSelect: (taskId: TaskId) => void;
};

/**
 * Review task that is not in the merge queue yet.
 */
export function TasksQueueWaitRow(props: TasksQueueWaitRowProps) {
  const selected = () => props.selectedId === props.task.id;
  return (
    <NshButton
      testID={`tasks-queue-wait-${props.task.id}`}
      accessibilityLabel={props.task.title}
      selected={selected()}
      onPress={() => props.onSelect(props.task.id)}
      class={[
        "px-3 py-2.5 flex-row items-start gap-3 hover:bg-surface-2",
        selected() ? "bg-accent-soft" : "",
        props.last ? "" : "border-b border-border",
      ].join(" ")}
    >
      <Text class="w-6 flex-none text-[13px] leading-[18px] font-semibold text-muted-foreground tabular-nums">
        {String(props.place)}
      </Text>
      <View class="flex-1 min-w-0 gap-0.5">
        <Text class="text-[13px] leading-[18px] font-semibold text-foreground text-left">
          {props.task.title}
        </Text>
        <Text class="text-[12px] leading-[16px] text-muted-foreground">
          Reviewer agent first, then queue
        </Text>
        <TasksQueueOverlap
          testID={`tasks-queue-wait-overlap-${props.task.id}`}
          taskId={props.task.id}
          status={props.task.status}
          tasks={props.tasks}
          overlaps={props.overlaps}
        />
      </View>
      <StatusPill
        testID={`tasks-queue-wait-status-${props.task.id}`}
        kind="review"
        label="Waits for review"
      />
    </NshButton>
  );
}
