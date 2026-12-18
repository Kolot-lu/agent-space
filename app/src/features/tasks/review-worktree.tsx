import type { JSX } from "nsh";
import { Text, View } from "nsh";
import type { BranchReview } from "../../generated";
import { Badge, Chip, Icon } from "../../ui";
import { countLabel } from "./plural";
import { ReviewFilesPanel } from "./review-files-panel";

export type ReviewWorktreeProps = {
  readonly review: BranchReview;
  readonly children?: JSX.Element;
};

/**
 * Branch → target chips, conflict status, and files panel for a worktree.
 */
export function ReviewWorktree(props: ReviewWorktreeProps) {
  const review = props.review;
  const conflictCount = review.conflicts.length;
  const hasConflicts = conflictCount > 0;
  return (
    <View testID="review-worktree" class="gap-3.5">
      <View class="flex-row items-center gap-2 flex-wrap">
        <Chip
          testID="review-branch-chip"
          icon="branch"
          mono
          label={review.branch}
        />
        <Icon name="chev-right" size={12} color="fg-3" decorative />
        <Chip testID="review-target-chip" label={review.target} />
        <If when={!hasConflicts}>
          <Badge
            testID="review-conflicts-none"
            status="done"
            label="No conflicts"
          />
        </If>
        <If when={hasConflicts}>
          <Badge
            testID="review-conflicts-some"
            status="failed"
            label={`Conflicts in ${countLabel(conflictCount, "file", "files")}`}
          />
        </If>
      </View>
      <If when={hasConflicts}>
        <View testID="review-conflicts-list" class="gap-1">
          <Text class="text-[12px] font-semibold text-destructive">
            Conflicts:
          </Text>
          <Each of={review.conflicts} key={(p) => p}>
            {(path) => (
              <Text class="font-mono text-[12px] leading-[17px] text-destructive">
                {path()}
              </Text>
            )}
          </Each>
        </View>
      </If>
      <ReviewFilesPanel review={review} />
      <If when={props.children != null}>{props.children}</If>
    </View>
  );
}
