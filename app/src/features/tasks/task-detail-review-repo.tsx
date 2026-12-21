import { Text, View } from "nsh";
import type { RepoReview } from "../../generated";
import { ReviewWorktree } from "./review-worktree";

export type TaskDetailReviewRepoProps = {
  readonly entry: RepoReview;
  readonly showHeading: boolean;
  readonly children?: unknown;
};

/**
 * One checkout's review block; optional repo-name heading when several repos.
 */
export function TaskDetailReviewRepo(props: TaskDetailReviewRepoProps) {
  return (
    <View
      testID={`review-repo-${props.entry.repo_name}`}
      class="gap-2"
    >
      <If when={props.showHeading}>
        <Text
          testID={`review-repo-heading-${props.entry.repo_name}`}
          class="text-[13px] font-semibold text-foreground"
        >
          {props.entry.repo_name}
        </Text>
      </If>
      <ReviewWorktree review={props.entry.review}>
        {props.children as never}
      </ReviewWorktree>
    </View>
  );
}
