import { Text, View } from "nsh";
import type {
  Checkpoint,
  CheckpointList,
  FileChange,
  TaskStatus,
} from "../../generated";
import { CheckpointItem } from "./checkpoint-item";

export type TaskDetailCheckpointsRepoProps = {
  readonly repoName: string;
  readonly showHeading: boolean;
  readonly list: CheckpointList;
  readonly status: TaskStatus;
  readonly agentName: string;
  readonly repoCount: number;
  readonly busy: boolean;
  readonly onDiff: (number: number) => void;
  readonly onAskRollback: (number: number) => void;
  readonly onCancelRollback: () => void;
  readonly onConfirmRollback: () => void;
  readonly confirmingNumber: number | null;
  readonly openDiffNumber: number | null;
  readonly diffFiles: readonly FileChange[] | null;
  readonly diffLoading: boolean;
};

/**
 * One checkout's checkpoint timeline; optional repo-name heading when several repos.
 */
export function TaskDetailCheckpointsRepo(props: TaskDetailCheckpointsRepoProps) {
  const items = props.list.items;
  const isDone = () => props.status.type === "done";
  const timelineId = () =>
    props.showHeading
      ? `checkpoints-timeline-${props.repoName}`
      : "checkpoints-timeline";
  const emptyId = () =>
    props.showHeading
      ? `checkpoints-empty-${props.repoName}`
      : "checkpoints-empty";
  return (
    <View
      testID={`checkpoints-repo-${props.repoName}`}
      class="gap-2"
    >
      <If when={props.showHeading}>
        <Text
          testID={`checkpoints-repo-heading-${props.repoName}`}
          class="text-[13px] font-semibold text-foreground"
        >
          {props.repoName}
        </Text>
      </If>
      <If when={items.length === 0}>
        <Text
          testID={emptyId()}
          class="text-[13px] leading-[18px] text-muted-foreground"
        >
          No checkpoints in this repository yet.
        </Text>
      </If>
      <If when={items.length > 0}>
        <View
          testID={timelineId()}
          class="flex-col border-l-2 border-line-2 ml-1.5"
        >
          <Each of={items} key={(c: Checkpoint) => String(c.number)}>
            {(item) => (
              <CheckpointItem
                checkpoint={item()}
                isCurrent={props.list.current === item().number}
                canRollback={
                  props.list.current !== item().number && !isDone()
                }
                confirming={props.confirmingNumber === item().number}
                agentName={props.agentName}
                repoCount={props.repoCount}
                diffOpen={props.openDiffNumber === item().number}
                diffFiles={
                  props.openDiffNumber === item().number
                    ? props.diffFiles
                    : null
                }
                diffLoading={
                  props.diffLoading &&
                  props.openDiffNumber === item().number
                }
                busy={props.busy}
                onDiff={() => props.onDiff(item().number)}
                onAskRollback={() => props.onAskRollback(item().number)}
                onCancelRollback={props.onCancelRollback}
                onConfirmRollback={props.onConfirmRollback}
              />
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}
