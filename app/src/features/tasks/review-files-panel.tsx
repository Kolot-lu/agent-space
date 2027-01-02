import { Text, View } from "nsh";
import type { BranchReview } from "../../generated";
import { countLabel } from "./plural";
import { isNothingToMerge } from "./review-diff-stats";
import { FileChangesPanel } from "./file-changes-panel";

export type ReviewFilesPanelProps = {
  readonly review: BranchReview;
};

/**
 * Changed-files panel for a worktree review: totals, rows, uncommitted line.
 */
export function ReviewFilesPanel(props: ReviewFilesPanelProps) {
  const review = props.review;
  const empty = isNothingToMerge(review);
  return (
    <View testID="review-files" class="gap-2">
      <If when={empty}>
        <Text
          testID="review-nothing-to-merge"
          class="text-[13px] leading-[18px] text-muted-foreground"
        >
          {`Nothing to merge — everything on this branch is already in ${review.target}.`}
        </Text>
      </If>
      <If when={!empty}>
        <FileChangesPanel
          testID="review-files-panel"
          files={review.files}
          conflicts={review.conflicts}
        />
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
