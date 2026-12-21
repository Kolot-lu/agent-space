import { Scroll, Text, View } from "nsh";
import type {
  CheckpointTarget,
  FileChange,
  RepoCheckpoints,
  RollbackOutcome,
  TaskCheckpoints,
  TaskStatus,
} from "../../generated";
import { Button, LoadingIndicator, TextInput } from "../../ui";
import {
  CHECKPOINT_LABEL_MAX,
  DEFAULT_CHECKPOINT_LABEL,
} from "./checkpoint-actions";
import { CheckpointRollbackBanner } from "./checkpoint-rollback-banner";
import { TaskDetailCheckpointsRepo } from "./task-detail-checkpoints-repo";

export type TaskDetailCheckpointsProps = {
  readonly status: TaskStatus;
  readonly agentName: string;
  readonly loading: boolean;
  readonly error: string | null;
  readonly data: TaskCheckpoints | null;
  readonly outcome: RollbackOutcome | null;
  readonly busy: boolean;
  readonly label: string;
  readonly labelError: string | null;
  readonly onLabelChange: (value: string) => void;
  readonly onSave: () => void;
  readonly onDiff: (number: number) => void;
  readonly onAskRollback: (number: number) => void;
  readonly onCancelRollback: () => void;
  readonly onConfirmRollback: () => void;
  readonly confirmingNumber: number | null;
  readonly openDiffNumber: number | null;
  readonly diffFiles: readonly FileChange[] | null;
  readonly diffLoading: boolean;
};

const UNAVAILABLE =
  "Checkpoints need an agent working in its own worktree.";
const EMPTY =
  "No checkpoints yet. One is saved when work starts, when the task is sent for review and when it is sent back.";
const INTRO =
  "Snapshots of the task branch. Rolling back keeps a backup, so a rollback can be undone too.";

/**
 * Checkpoints tab: timeline, diff toggle, rollback confirm, save form.
 */
export function TaskDetailCheckpoints(props: TaskDetailCheckpointsProps) {
  return (
    <Scroll
      testID="task-detail-checkpoints"
      class="flex-1 min-h-0"
      contentClass="gap-3.5 pb-4"
    >
      <Text
        testID="checkpoints-intro"
        class="text-[13px] leading-[18px] text-muted-foreground"
      >
        {INTRO}
      </Text>
      <If when={props.outcome != null}>
        <CheckpointRollbackBanner
          outcome={props.outcome as RollbackOutcome}
          agentName={props.agentName}
        />
      </If>
      <If when={props.loading}>
        <LoadingIndicator
          label="Loading checkpoints"
          testID="checkpoints-loading"
        />
      </If>
      <If when={props.error != null && !props.loading}>
        <Text
          testID="checkpoints-load-error"
          class="text-[13px] text-destructive"
        >
          {props.error}
        </Text>
      </If>
      <If when={!props.loading && props.error == null && props.data != null}>
        <CheckpointsBody tab={props} data={props.data as TaskCheckpoints} />
      </If>
    </Scroll>
  );
}

function CheckpointsBody(props: {
  readonly tab: TaskDetailCheckpointsProps;
  readonly data: TaskCheckpoints;
}) {
  const target = props.data.target;
  return (
    <>
      <If when={target.type === "no_assignee" || target.type === "in_place"}>
        <Text
          testID="checkpoints-unavailable"
          class="text-[13px] leading-[18px] text-foreground"
        >
          {UNAVAILABLE}
        </Text>
      </If>
      <If when={target.type === "worktrees"}>
        <WorktreeCheckpoints
          repos={
            (target as Extract<CheckpointTarget, { type: "worktrees" }>).repos
          }
          tab={props.tab}
        />
      </If>
    </>
  );
}

function WorktreeCheckpoints(props: {
  readonly repos: RepoCheckpoints[];
  readonly tab: TaskDetailCheckpointsProps;
}) {
  const allEmpty = () =>
    props.repos.every((repo) => repo.list.items.length === 0);
  const tooLong = () => props.tab.label.trim().length > CHECKPOINT_LABEL_MAX;
  const canSave = () =>
    props.tab.label.trim().length > 0 && !tooLong() && !props.tab.busy;
  return (
    <View class="gap-3.5">
      <If when={allEmpty()}>
        <Text
          testID="checkpoints-empty"
          class="text-[13px] leading-[18px] text-muted-foreground"
        >
          {EMPTY}
        </Text>
      </If>
      <If when={!allEmpty()}>
        <View class="gap-3.5">
          <Each of={props.repos} key={(repo: RepoCheckpoints) => repo.repo}>
            {(repo) => (
              <TaskDetailCheckpointsRepo
                repoName={repo().repo_name}
                showHeading={props.repos.length > 1}
                list={repo().list}
                status={props.tab.status}
                agentName={props.tab.agentName}
                repoCount={props.repos.length}
                busy={props.tab.busy}
                onDiff={props.tab.onDiff}
                onAskRollback={props.tab.onAskRollback}
                onCancelRollback={props.tab.onCancelRollback}
                onConfirmRollback={props.tab.onConfirmRollback}
                confirmingNumber={props.tab.confirmingNumber}
                openDiffNumber={props.tab.openDiffNumber}
                diffFiles={props.tab.diffFiles}
                diffLoading={props.tab.diffLoading}
              />
            )}
          </Each>
        </View>
      </If>
      <View testID="checkpoints-save" class="gap-2">
        <Text class="text-[12px] font-medium text-foreground">
          Save checkpoint
        </Text>
        <TextInput
          testID="checkpoints-label-input"
          value={props.tab.label}
          onChange={props.tab.onLabelChange}
          disabled={props.tab.busy}
          placeholder={DEFAULT_CHECKPOINT_LABEL}
          accessibilityLabel="Checkpoint label"
        />
        <If when={tooLong() || props.tab.labelError != null}>
          <Text
            testID="checkpoints-label-error"
            class="text-[12px] leading-[16px] text-destructive"
          >
            {tooLong()
              ? `Label must be at most ${CHECKPOINT_LABEL_MAX} characters.`
              : (props.tab.labelError ?? "")}
          </Text>
        </If>
        <Button
          testID="checkpoints-save-button"
          label="Save checkpoint"
          size="sm"
          variant="primary"
          disabled={!canSave()}
          busy={props.tab.busy}
          onPress={props.tab.onSave}
          class="self-start"
        />
      </View>
    </View>
  );
}
