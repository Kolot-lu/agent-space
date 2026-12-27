import { Text, View } from "nsh";
import type {
  ApproveOutcome,
  BranchReview,
  RepoReview,
  ReviewTarget,
  TaskStatus,
} from "../../generated";
import { Banner, Button } from "../../ui";
import { ReviewerDecideNote } from "../reviewer/reviewer-block";
import { ReviewSendBack } from "./review-send-back";
import { TaskDetailReviewRepo } from "./task-detail-review-repo";

export type ReviewLoadedProps = {
  readonly status: TaskStatus;
  readonly target: ReviewTarget;
  readonly mayInclude: readonly string[];
  readonly outcome: ApproveOutcome | null;
  readonly comment: string;
  readonly onCommentChange: (value: string) => void;
  readonly onApprove: () => void;
  readonly onSendBack: () => void;
  readonly busy: boolean;
  readonly sendError: string | null;
  readonly reviewOpen: boolean;
  readonly held: boolean;
};

/**
 * Loaded Review tab body: worktrees, in-place copy, Approve and Send back.
 */
export function ReviewLoaded(props: ReviewLoadedProps) {
  const inReview = () => props.status.type === "review";
  const isDone = () => props.outcome?.type === "done";
  const showActions = () => inReview() && !isDone();
  const showApprove = () => showActions() && !props.held;
  const repos = () => worktreeRepos(props.target);
  const conflicts = () =>
    repos().some((entry) => entry.review.conflicts.length > 0);
  const approveDisabled = () =>
    !inReview() || conflicts() || props.busy || isDone();
  const approveReason = () =>
    approveDisableReason({
      inReview: inReview(),
      conflicts: conflicts(),
      done: isDone(),
    });
  const approveLabel = () => {
    const list = repos();
    if (list.length === 0) {
      return "Approve";
    }
    if (list.length === 1) {
      return `Approve & merge into ${list[0]!.review.target}`;
    }
    return "Approve & merge all repositories";
  };

  return (
    <>
      <If when={!inReview() && !isDone()}>
        <WaitingCopy target={props.target} />
      </If>
      <If when={inReview() || isDone()}>
        <If when={inPlaceReviewText(props.target) != null}>
          <InPlaceBlock
            text={inPlaceReviewText(props.target)!}
            showApprove={showApprove()}
            disabled={approveDisabled()}
            busy={props.busy}
            onApprove={props.onApprove}
            reviewOpen={props.reviewOpen}
          />
        </If>
        <If when={repos().length > 0}>
          <View class="gap-3.5">
            <If when={!isDone() && props.mayInclude.length > 0}>
              <MayIncludeNotice titles={props.mayInclude} />
            </If>
            <Each of={repos()} key={(entry: RepoReview) => entry.repo}>
              {(entry) => (
                <TaskDetailReviewRepo
                  entry={entry()}
                  showHeading={repos().length > 1}
                />
              )}
            </Each>
            <If when={showActions()}>
              <View class="gap-2">
                <If when={showApprove()}>
                  <Button
                    testID="review-approve"
                    label={approveLabel()}
                    icon="branch"
                    variant="primary"
                    disabled={approveDisabled()}
                    busy={props.busy}
                    onPress={props.onApprove}
                    class="self-start"
                  />
                  <If when={approveReason() != null}>
                    <Text
                      testID="review-approve-reason"
                      class="text-[12px] text-muted-foreground"
                    >
                      {approveReason()}
                    </Text>
                  </If>
                </If>
                <ReviewSendBack
                  comment={props.comment}
                  onCommentChange={props.onCommentChange}
                  onSend={props.onSendBack}
                  busy={props.busy}
                  error={props.sendError}
                />
                <ReviewerDecideNote open={props.reviewOpen} />
              </View>
            </If>
          </View>
        </If>
      </If>
    </>
  );
}

function MayIncludeNotice(props: { readonly titles: readonly string[] }) {
  const titles = () => props.titles.map((title) => `“${title}”`).join(", ");
  return (
    <Banner
      tone="warn"
      testID="review-may-include"
      class="rounded-(--radius) border"
    >
      <Text
        testID="review-may-include-text"
        class="text-[13px] leading-[18px] text-foreground"
      >
        {`This diff may also contain work from: ${titles()}`}
      </Text>
    </Banner>
  );
}

function WaitingCopy(props: { readonly target: ReviewTarget }) {
  const facts = branchFacts(props.target);
  const line =
    facts != null
      ? `Review opens when the agent reports. Current branch: ${facts}.`
      : "Review opens when the agent reports.";
  return (
    <Text testID="review-waiting" class="text-[13px] text-muted-foreground">
      {line}
    </Text>
  );
}

function InPlaceBlock(props: {
  readonly text: string;
  readonly showApprove: boolean;
  readonly disabled: boolean;
  readonly busy: boolean;
  readonly onApprove: () => void;
  readonly reviewOpen: boolean;
}) {
  return (
    <View testID="review-inplace" class="gap-3">
      <Text class="text-[13px] leading-[18px] text-foreground">{props.text}</Text>
      <If when={props.showApprove}>
        <Button
          testID="review-approve"
          label="Approve"
          variant="primary"
          disabled={props.disabled}
          busy={props.busy}
          onPress={props.onApprove}
          class="self-start"
        />
        <ReviewerDecideNote open={props.reviewOpen} />
      </If>
    </View>
  );
}

function inPlaceReviewText(target: ReviewTarget): string | null {
  if (target.type === "no_assignee") {
    return "Approving only marks the task done.";
  }
  if (target.type === "in_place") {
    return "Nothing to merge: this agent has no branch of its own. Approving only marks the task done.";
  }
  return null;
}

function worktreeRepos(target: ReviewTarget): RepoReview[] {
  return target.type === "worktrees" ? target.repos : [];
}

function branchFacts(target: ReviewTarget): string | null {
  const repos = worktreeRepos(target);
  if (repos.length === 0) {
    return null;
  }
  if (repos.length === 1) {
    return singleBranchFacts(repos[0]!.review);
  }
  return repos
    .map((entry) => `${entry.repo_name}: ${singleBranchFacts(entry.review)}`)
    .join("; ");
}

function singleBranchFacts(review: BranchReview): string {
  const parts: string[] = [];
  if (review.commits_ahead > 0) {
    parts.push(
      `${review.commits_ahead} commit${review.commits_ahead === 1 ? "" : "s"}`,
    );
  }
  if (review.files.length > 0) {
    parts.push(`${review.files.length} files`);
  }
  if (parts.length === 0) {
    return `${review.branch} → ${review.target}`;
  }
  return `${review.branch} → ${review.target}, ${parts.join(", ")}`;
}

function approveDisableReason(args: {
  readonly inReview: boolean;
  readonly conflicts: boolean;
  readonly done: boolean;
}): string | null {
  if (args.done) return null;
  if (!args.inReview) return "Approve is available when the task is in Review.";
  return args.conflicts ? "Resolve conflicts before approving." : null;
}
