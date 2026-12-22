import { Text, View } from "nsh";
import type { ApproveOutcome, RepoFiles, RepoMerge } from "../../generated";
import { Banner } from "../../ui";
import {
  dirtyMessage,
  doneMessage,
  queuedMessage,
  refusalTitle,
} from "./review-outcome-text";

export type ReviewOutcomeBannerProps = {
  readonly outcome: ApproveOutcome;
  readonly target: string;
};

/**
 * Result banner after Approve (merged / approved / queued / conflicts / dirty / partial).
 */
export function ReviewOutcomeBanner(props: ReviewOutcomeBannerProps) {
  const outcome = props.outcome;
  if (outcome.type === "done") {
    return (
      <Banner
        tone="info"
        icon="check-circle"
        testID="review-outcome-done"
        class="rounded-(--radius) border border-border"
      >
        <Text class="text-[13px] leading-[18px] text-foreground">
          {doneMessage(outcome.merges, props.target)}
        </Text>
      </Banner>
    );
  }
  if (outcome.type === "queued") {
    return (
      <Banner
        tone="info"
        icon="activity"
        testID="review-outcome-queued"
        class="rounded-(--radius) border border-border"
      >
        <Text class="text-[13px] leading-[18px] text-foreground">
          {queuedMessage(outcome.repos)}
        </Text>
      </Banner>
    );
  }
  if (outcome.type === "conflicts") {
    return (
      <Banner
        tone="warn"
        icon="warn"
        testID="review-outcome-conflicts"
        class="rounded-(--radius) border border-border"
      >
        <View class="gap-1">
          <Text class="text-[13px] leading-[18px] text-foreground">
            {refusalTitle("Conflicts", outcome.repos)}
          </Text>
          <Each of={flatFiles(outcome.repos)} key={(f) => f}>
            {(path) => (
              <Text class="font-mono text-[12px] text-foreground">{path()}</Text>
            )}
          </Each>
        </View>
      </Banner>
    );
  }
  if (outcome.type === "target_dirty") {
    return (
      <Banner
        tone="warn"
        icon="warn"
        testID="review-outcome-dirty"
        class="rounded-(--radius) border border-border"
      >
        <Text class="text-[13px] leading-[18px] text-foreground">
          {dirtyMessage(outcome.repos, props.target)}
        </Text>
      </Banner>
    );
  }
  if (outcome.type === "pull_requests") {
    return (
      <Banner
        tone="info"
        testID="review-outcome-pull-requests"
        class="rounded-(--radius) border border-border"
      >
        <Text class="text-[13px] leading-[18px] text-foreground">
          {`Opened ${outcome.prs.map((pr) => `${pr.repo_name} #${pr.number}`).join(", ")}.`}
        </Text>
      </Banner>
    );
  }
  return (
    <Banner
      tone="warn"
      icon="warn"
      testID="review-outcome-partial"
      class="rounded-(--radius) border border-border"
    >
      <Text class="text-[13px] leading-[18px] text-foreground">
        {partialMessage(outcome.merged, outcome.stopped, outcome.reason)}
      </Text>
    </Banner>
  );
}

function partialMessage(
  merged: readonly RepoMerge[],
  stopped: RepoFiles,
  reason: string,
): string {
  const mergedNames = merged.map((item) => item.repo_name).join(", ");
  const prefix =
    mergedNames.length > 0 ? `Merged ${mergedNames}; stopped in ` : "Stopped in ";
  return `${prefix}${stopped.repo_name} (${reason}): ${stopped.files.join(", ")}.`;
}

function flatFiles(repos: readonly RepoFiles[]): string[] {
  if (repos.length <= 1) {
    return repos[0]?.files ?? [];
  }
  return repos.flatMap((repo) =>
    repo.files.map((path) => `${repo.repo_name}:${path}`),
  );
}
