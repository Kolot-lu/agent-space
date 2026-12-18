import { Text, View } from "nsh";
import type { BranchReview, FileChange } from "../../generated";
import { Panel } from "../../ui";
import { countLabel } from "./plural";
import { isNothingToMerge, sumDiffTotals } from "./review-diff-stats";

export type ReviewFilesPanelProps = {
  readonly review: BranchReview;
};

/**
 * Changed-files panel for a worktree review: totals, rows, uncommitted line.
 */
export function ReviewFilesPanel(props: ReviewFilesPanelProps) {
  const review = props.review;
  const totals = sumDiffTotals(review.files);
  const empty = isNothingToMerge(review);
  const conflictSet = new Set(review.conflicts);
  return (
    <View testID="review-files" class="gap-2">
      <If when={empty}>
        <Text
          testID="review-nothing-to-merge"
          class="text-[13px] leading-[18px] text-muted-foreground"
        >
          Nothing to merge — this branch has no changes beyond the target.
        </Text>
      </If>
      <If when={!empty}>
        <Panel class="overflow-hidden" testID="review-files-panel">
          <View class="flex-row px-3 py-1.5 border-b border-line bg-surface-2">
            <Text class="flex-1 text-[12px] font-semibold text-foreground">
              {`${countLabel(review.files.length, "file", "files")} changed`}
            </Text>
            <Text class="text-[12px] font-mono">
              <Text class="text-add">{`+${totals.added}`}</Text>
              <Text class="text-muted-foreground"> </Text>
              <Text class="text-del">{`−${totals.removed}`}</Text>
            </Text>
          </View>
          <View class="flex-col">
            <Each of={review.files} key={(f: FileChange) => f.path}>
              {(file) => (
                <FileRow
                  file={file()}
                  conflict={conflictSet.has(file().path)}
                />
              )}
            </Each>
          </View>
        </Panel>
        <If when={review.uncommitted_files > 0}>
          <Text
            testID="review-uncommitted"
            class="text-[12px] leading-[16px] text-muted-foreground"
          >
            {`${countLabel(review.uncommitted_files, "uncommitted file", "uncommitted files")} — committed on approve`}
          </Text>
        </If>
      </If>
    </View>
  );
}

function FileRow(props: {
  readonly file: FileChange;
  readonly conflict: boolean;
}) {
  const file = props.file;
  const pathClass = props.conflict
    ? "flex-1 font-mono text-[12px] leading-[17px] text-destructive"
    : "flex-1 font-mono text-[12px] leading-[17px] text-foreground";
  return (
    <View class="flex-row items-center px-3 py-1.5 border-b border-line last:border-b-0">
      <Text class={pathClass}>{file.path}</Text>
      <If when={props.conflict}>
        <Text
          testID="review-file-conflict"
          class="text-[11px] text-destructive mr-2"
        >
          conflict
        </Text>
      </If>
      <If when={file.binary}>
        <Text
          testID="review-file-binary"
          class="text-[11px] text-muted-foreground"
        >
          binary
        </Text>
      </If>
      <If when={!file.binary}>
        <Text class="font-mono text-[12px]">
          <If when={file.added > 0}>
            <Text class="text-add">{`+${file.added}`}</Text>
          </If>
          <If when={file.added > 0 && file.removed > 0}>
            <Text class="text-muted-foreground"> </Text>
          </If>
          <If when={file.removed > 0}>
            <Text class="text-del">{`−${file.removed}`}</Text>
          </If>
        </Text>
      </If>
    </View>
  );
}
