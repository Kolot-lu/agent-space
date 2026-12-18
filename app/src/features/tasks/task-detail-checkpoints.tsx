import { Scroll, Text, View } from "nsh";
import type {
  Checkpoint,
  CheckpointTarget,
  FileChange,
  RollbackOutcome,
  TaskCheckpoints,
  TaskStatus,
} from "../../generated";
import {
  Banner,
  Button,
  LoadingIndicator,
  TextInput,
} from "../../ui";
import {
  CHECKPOINT_LABEL_MAX,
  DEFAULT_CHECKPOINT_LABEL,
} from "./checkpoint-actions";
import { CheckpointItem } from "./checkpoint-item";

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
        <RollbackResultBanner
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
        <CheckpointsBody {...props} data={props.data as TaskCheckpoints} />
      </If>
    </Scroll>
  );
}

function CheckpointsBody(
  props: TaskDetailCheckpointsProps & { readonly data: TaskCheckpoints },
) {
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
      <If when={target.type === "worktree"}>
        <WorktreeCheckpoints
          list={(target as Extract<CheckpointTarget, { type: "worktree" }>).list}
          status={props.status}
          agentName={props.agentName}
          busy={props.busy}
          label={props.label}
          labelError={props.labelError}
          onLabelChange={props.onLabelChange}
          onSave={props.onSave}
          onDiff={props.onDiff}
          onAskRollback={props.onAskRollback}
          onCancelRollback={props.onCancelRollback}
          onConfirmRollback={props.onConfirmRollback}
          confirmingNumber={props.confirmingNumber}
          openDiffNumber={props.openDiffNumber}
          diffFiles={props.diffFiles}
          diffLoading={props.diffLoading}
        />
      </If>
    </>
  );
}

type WorktreeCheckpointsProps = Pick<
  TaskDetailCheckpointsProps,
  | "status"
  | "agentName"
  | "busy"
  | "label"
  | "labelError"
  | "onLabelChange"
  | "onSave"
  | "onDiff"
  | "onAskRollback"
  | "onCancelRollback"
  | "onConfirmRollback"
  | "confirmingNumber"
  | "openDiffNumber"
  | "diffFiles"
  | "diffLoading"
> & {
  readonly list: { items: Checkpoint[]; current?: number };
};

function WorktreeCheckpoints(props: WorktreeCheckpointsProps) {
  const items = props.list.items;
  const isDone = () => props.status.type === "done";
  const tooLong = () => props.label.trim().length > CHECKPOINT_LABEL_MAX;
  const canSave = () =>
    props.label.trim().length > 0 && !tooLong() && !props.busy;
  return (
    <View class="gap-3.5">
      <If when={items.length === 0}>
        <Text
          testID="checkpoints-empty"
          class="text-[13px] leading-[18px] text-muted-foreground"
        >
          {EMPTY}
        </Text>
      </If>
      <If when={items.length > 0}>
        <View
          testID="checkpoints-timeline"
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
      <View testID="checkpoints-save" class="gap-2">
        <Text class="text-[12px] font-medium text-foreground">
          Save checkpoint
        </Text>
        <TextInput
          testID="checkpoints-label-input"
          value={props.label}
          onChange={props.onLabelChange}
          disabled={props.busy}
          placeholder={DEFAULT_CHECKPOINT_LABEL}
          accessibilityLabel="Checkpoint label"
        />
        <If when={tooLong() || props.labelError != null}>
          <Text
            testID="checkpoints-label-error"
            class="text-[12px] leading-[16px] text-destructive"
          >
            {tooLong()
              ? `Label must be at most ${CHECKPOINT_LABEL_MAX} characters.`
              : (props.labelError ?? "")}
          </Text>
        </If>
        <Button
          testID="checkpoints-save-button"
          label="Save checkpoint"
          size="sm"
          variant="primary"
          disabled={!canSave()}
          busy={props.busy}
          onPress={props.onSave}
          class="self-start"
        />
      </View>
    </View>
  );
}

function RollbackResultBanner(props: {
  readonly outcome: RollbackOutcome;
  readonly agentName: string;
}) {
  return (
    <Banner
      tone="info"
      icon="check-circle"
      testID="checkpoints-rollback-result"
      class="rounded-(--radius) border border-border"
    >
      <View class="gap-1">
        <Text class="text-[13px] leading-[18px] text-foreground">
          {`Rolled back. Backup saved as “${props.outcome.backup.label}”.`}
        </Text>
        <If when={props.outcome.paused_agent}>
          <Text
            testID="checkpoints-paused-note"
            class="text-[13px] leading-[18px] text-foreground"
          >
            {`${props.agentName} is paused — resume it when ready.`}
          </Text>
        </If>
      </View>
    </Banner>
  );
}
