import { Scroll, Text, View, computed, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type {
  ApproveOutcome,
  ProjectId,
  ReviewTarget,
  TaskId,
  TaskStatus,
} from "../../generated";
import { Banner, LoadingIndicator } from "../../ui";
import { ReviewerBlock } from "../reviewer/reviewer-block";
import { ReviewMergeQueue } from "./review-merge-queue";
import { ReviewPullRequest } from "./review-pull-request";
import { ReviewOutcomeBanner } from "./review-outcome-banner";
import { ReviewLoaded } from "./task-detail-review-loaded";

export type TaskDetailReviewProps = {
  readonly status: TaskStatus;
  readonly loading: boolean;
  readonly error: string | null;
  readonly target: ReviewTarget | null;
  readonly mayInclude: readonly string[];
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
  const held = signal(false);
  // By value: these come from the task, so a saved task would read every block again.
  const client = computed(() => props.client);
  const project = computed(() => props.project);
  const task = computed(() => props.task);
  const reviewed = computed(() => reviewHost(client(), project(), task()));
  return (
    <Scroll
      testID="task-detail-review"
      class="flex-1 min-h-0"
      contentClass="gap-3.5 pb-4"
    >
      <If when={reviewed()}>
        {(host) => (
          <View class="gap-3.5">
            <ReviewerBlock client={host().client} project={host().project} task={host().task} onOpenChange={(open) => reviewOpen.set(open)} />
            <ReviewPullRequest
              client={host().client}
              project={host().project}
              task={host().task}
            />
            <ReviewMergeQueue
              client={host().client}
              project={host().project}
              task={host().task}
              onHeldChange={(next) => held.set(next)}
            />
          </View>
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
          mayInclude={props.mayInclude}
          outcome={props.outcome}
          comment={props.comment}
          onCommentChange={props.onCommentChange}
          onApprove={props.onApprove}
          onSendBack={props.onSendBack}
          busy={props.busy}
          sendError={props.sendError}
          reviewOpen={reviewOpen()}
          held={held()}
        />
      </If>
      <If when={props.actionError != null}>
        <Banner
          tone="fail"
          testID="review-action-error"
          class="rounded-(--radius) border"
        >
          <Text class="text-[13px] leading-[18px] text-foreground">
            {props.actionError}
          </Text>
        </Banner>
      </If>
    </Scroll>
  );
}

function reviewHost(
  client: DaemonClient | undefined,
  project: ProjectId | undefined,
  task: TaskId | undefined,
): {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly task: TaskId;
} | null {
  if (client == null || project == null || task == null) {
    return null;
  }
  return { client, project, task };
}

function mergeTargetOf(target: ReviewTarget | null): string {
  if (target == null || target.type !== "worktrees") {
    return "main";
  }
  return target.repos[0]?.review.target ?? "main";
}
