import type { Overlap, Task, TaskId } from "../../generated";
import { Chip } from "../../ui";
import {
  overlapChipCopy,
  showsOverlapChip,
  taskTitles,
} from "./overlap-chip";

export type TasksQueueOverlapProps = {
  readonly taskId: TaskId;
  readonly status: Task["status"] | undefined;
  readonly tasks: readonly Task[] | null;
  readonly overlaps: readonly Overlap[];
  readonly testID: string;
};

/**
 * Overlap chip from the same board helper, shown on queue and wait rows.
 */
export function TasksQueueOverlap(props: TasksQueueOverlapProps) {
  const copy = () => rowOverlap(props);
  return (
    <If when={copy()}>
      {(item) => (
        <Chip
          testID={props.testID}
          label={item().text}
          accessibilityLabel={item().accessibilityLabel}
          icon="warn"
          tone="warning"
          wrap
        />
      )}
    </If>
  );
}

function rowOverlap(props: TasksQueueOverlapProps) {
  if (props.status == null || !showsOverlapChip(props.status)) {
    return null;
  }
  return overlapChipCopy(
    props.taskId,
    props.overlaps,
    taskTitles(props.tasks ?? []),
  );
}
