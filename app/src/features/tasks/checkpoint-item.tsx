import { Text, View } from "nsh";
import type { Checkpoint, FileChange } from "../../generated";
import { Banner, Button } from "../../ui";
import {
  checkpointDetailLine,
  formatCheckpointTime,
} from "./checkpoint-time";
import { FileChangesPanel } from "./file-changes-panel";

export type CheckpointItemProps = {
  readonly checkpoint: Checkpoint;
  readonly isCurrent: boolean;
  readonly canRollback: boolean;
  readonly confirming: boolean;
  readonly agentName: string;
  /** When greater than 1, confirm copy mentions all repositories. */
  readonly repoCount?: number;
  readonly diffOpen: boolean;
  readonly diffFiles: readonly FileChange[] | null;
  readonly diffLoading: boolean;
  readonly busy: boolean;
  readonly onDiff: () => void;
  readonly onAskRollback: () => void;
  readonly onCancelRollback: () => void;
  readonly onConfirmRollback: () => void;
};

/**
 * One timeline row: label, time, stats, Diff / Roll back, optional confirm + diff.
 */
export function CheckpointItem(props: CheckpointItemProps) {
  const cp = props.checkpoint;
  return (
    <View
      testID={`checkpoint-item-${cp.number}`}
      class="relative pl-4 pb-3.5"
    >
      <View
        class={[
          "absolute left-[-6px] top-[3px] w-[10px] h-[10px] rounded-full border-2 border-surface",
          props.isCurrent ? "bg-accent" : "bg-muted-foreground",
        ].join(" ")}
      />
      <View class="flex-row items-center gap-2 flex-wrap">
        <Text
          testID={`checkpoint-label-${cp.number}`}
          class="text-[13px] leading-[18px] font-semibold text-foreground"
        >
          {cp.label}
        </Text>
        <Text
          testID={`checkpoint-time-${cp.number}`}
          class="font-mono text-[12px] leading-[16px] text-muted-foreground"
        >
          {formatCheckpointTime(cp.created_at)}
        </Text>
        <If when={props.isCurrent}>
          <View
            testID={`checkpoint-current-${cp.number}`}
            accessibilityLabel="Current"
            class="flex-row items-center self-start rounded-(--radius-sm) h-(--status-h) px-1.5 bg-accent-soft"
          >
            <Text class="text-[11px] text-accent">Current</Text>
          </View>
        </If>
      </View>
      <Text
        testID={`checkpoint-detail-${cp.number}`}
        class="text-[12px] leading-[16px] text-muted-foreground mt-0.5"
      >
        {checkpointDetailLine({
          files: cp.files,
          added: cp.added,
          removed: cp.removed,
        })}
      </Text>
      <View class="flex-row gap-1.5 mt-1.5 flex-wrap">
        <Button
          testID={`checkpoint-diff-${cp.number}`}
          label="Diff"
          icon="diff"
          size="sm"
          busy={props.diffLoading}
          disabled={props.busy}
          onPress={props.onDiff}
        />
        <If when={props.canRollback}>
          <Button
            testID={`checkpoint-rollback-${cp.number}`}
            label="Roll back to here"
            icon="history"
            size="sm"
            disabled={props.busy}
            onPress={props.onAskRollback}
          />
        </If>
      </View>
      <If when={props.confirming}>
        <Banner
          tone="warn"
          icon="warn"
          testID={`checkpoint-confirm-${cp.number}`}
          accessibilityLabel="Confirm rollback"
          class="mt-2 rounded-(--radius) border border-border"
          actions={
            <>
              <Button
                testID={`checkpoint-confirm-cancel-${cp.number}`}
                label="Cancel"
                size="sm"
                disabled={props.busy}
                onPress={props.onCancelRollback}
              />
              <Button
                testID={`checkpoint-confirm-go-${cp.number}`}
                label="Roll back"
                size="sm"
                variant="primary"
                busy={props.busy}
                onPress={props.onConfirmRollback}
              />
            </>
          }
        >
          <Text class="text-[13px] leading-[18px] text-foreground">
            {rollbackConfirmText(cp.label, props.agentName, props.repoCount ?? 1)}
          </Text>
        </Banner>
      </If>
      <If when={props.diffOpen && props.diffFiles != null}>
        <View class="mt-2" testID={`checkpoint-diff-panel-${cp.number}`}>
          <FileChangesPanel
            testID={`checkpoint-files-${cp.number}`}
            files={props.diffFiles as FileChange[]}
            emptyText="No file changes versus the current worktree."
          />
        </View>
      </If>
    </View>
  );
}

function rollbackConfirmText(
  label: string,
  agentName: string,
  repoCount: number,
): string {
  const scope =
    repoCount > 1
      ? ` across all ${repoCount} repositories`
      : "";
  return `Roll back to “${label}”?${scope} ${agentName} pauses; later work is saved as a backup checkpoint, so you can undo this.`;
}
