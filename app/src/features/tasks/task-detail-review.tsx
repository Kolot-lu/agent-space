import { Scroll, Text, View, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type {
  ApproveOutcome,
  BranchReview,
  ProjectId,
  RepoReview,
  ReviewTarget,
  TaskId,
  TaskStatus,
} from "../../generated";
import { Button, LoadingIndicator } from "../../ui";
import { ReviewerBlock, ReviewerDecideNote } from "../reviewer/reviewer-block";
import { ReviewOutcomeBanner } from "./review-outcome-banner";
import { ReviewSendBack } from "./review-send-back";
import { TaskDetailReviewRepo } from "./task-detail-review-repo";

export type TaskDetailReviewProps = {
  readonly status: TaskStatus;
  readonly loading: boolean;
  readonly error: string | null;
  readonly target: ReviewTarget | null;
  readonly outcome: ApproveOutcome | null;
  readonly comment: string;
  readonly onCommentChange: (value: string) => void;
  readonly onApprove: () => void;
  readonly onSendBack: () => void;
  readonly busy: boolean;
  readonly sendError: string | null;
  readonly actionError: string | null;
  readonly client?: DaemonClient;
  readonly project?: ProjectId;
  readonly task?: TaskId;
};

/**
 * Review tab: worktree merge UI, in-place / no-assignee, or waiting copy.
 */
export function TaskDetailReview(props: TaskDetailReviewProps) {
  const reviewOpen = signal(false);
  return (
    <Scroll
      testID="task-detail-review"
      class="flex-1 min-h-0"
      contentClass="gap-3.5 pb-4"
    >
      <If when={reviewHost(props)}>
        {(host) => (
          <ReviewerBlock
            client={host().client}
            project={host().project}
            task={host().task}
            onOpenChange={(open) => reviewOpen.set(open)}
          />
        )}
      </If>
      <If when={props.loading}>
        <LoadingIndicator label="Loading review" testID="review-loading" />
      </If>
      <If when={props.error != null && !props.loading}>
        <Text testID="review-load-error" class="text-[13px] text-destructive">
          {props.error}
        </Text>
      </If>
      <If when={props.outcome != null}>
        <ReviewOutcomeBanner
          outcome={props.outcome as ApproveOutcome}
          target={mergeTargetOf(props.target)}
        />
      </If>
      <If when={!props.loading && props.error == null && props.target != null}>
        <ReviewLoaded
          status={props.status}
          target={props.target as ReviewTarget}
          outcome={props.outcome}
          comment={props.comment}
          onCommentChange={props.onCommentChange}
          onApprove={props.onApprove}
          onSendBack={props.onSendBack}
          busy={props.busy}
          sendError={props.sendError}
          reviewOpen={reviewOpen()}
        />
      </If>
      <If when={props.actionError != null}>
        <Text testID="review-action-error" class="text-[13px] text-destructive">
          {props.actionError}
        </Text>
      </If>
    </Scroll>
  );
}

type LoadedProps = Omit<
  TaskDetailReviewProps,
  "loading" | "error" | "actionError" | "target"
> & {
  readonly target: ReviewTarget;
  readonly reviewOpen: boolean;
};

function ReviewLoaded(props: LoadedProps) {
  const inReview = () => props.status.type === "review";
  const isDone = () => props.outcome?.type === "done";
  const showActions = () => inReview() && !isDone();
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
            showApprove={showActions()}
            disabled={approveDisabled()}
            busy={props.busy}
            onApprove={props.onApprove}
            reviewOpen={props.reviewOpen}
          />
        </If>
        <If when={repos().length > 0}>
          <View class="gap-3.5">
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

function reviewHost(props: TaskDetailReviewProps): {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly task: TaskId;
} | null {
  if (props.client == null || props.project == null || props.task == null) {
    return null;
  }
  return { client: props.client, project: props.project, task: props.task };
}

function inPlaceReviewText(target: ReviewTarget): string | null {
  if (target.type === "no_assignee") {
    return "Approving only marks the task done.";
  }
  if (target.type === "in_place") {
    return "This agent works in the project folder; approving only marks the task done.";
  }
  return null;
}

function worktreeRepos(target: ReviewTarget): RepoReview[] {
  return target.type === "worktrees" ? target.repos : [];
}

function mergeTargetOf(target: ReviewTarget | null): string {
  const repos = target != null ? worktreeRepos(target) : [];
  return repos[0]?.review.target ?? "main";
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
