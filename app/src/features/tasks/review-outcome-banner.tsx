import { Text, View } from "nsh";
import type { ApproveOutcome } from "../../generated";
import { Banner } from "../../ui";
import { shortSha } from "./review-diff-stats";

export type ReviewOutcomeBannerProps = {
  readonly outcome: ApproveOutcome;
  readonly target: string;
};

/**
 * Result banner after Approve (merged / approved / conflicts / dirty target).
 */
export function ReviewOutcomeBanner(props: ReviewOutcomeBannerProps) {
  const outcome = props.outcome;
  if (outcome.type === "done") {
    const message =
      outcome.merge != null && outcome.merge !== ""
        ? `Merged into ${props.target} (${shortSha(outcome.merge)}).`
        : "Approved.";
    return (
      <Banner
        tone="info"
        icon="check-circle"
        testID="review-outcome-done"
        class="rounded-(--radius) border border-border"
      >
        <Text class="text-[13px] leading-[18px] text-foreground">{message}</Text>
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
            Conflicts — send it back to the agent to resolve.
          </Text>
          <Each of={outcome.files} key={(f) => f}>
            {(path) => (
              <Text class="font-mono text-[12px] text-foreground">{path()}</Text>
            )}
          </Each>
        </View>
      </Banner>
    );
  }
  return (
    <Banner
      tone="warn"
      icon="warn"
      testID="review-outcome-dirty"
      class="rounded-(--radius) border border-border"
    >
      <View class="gap-1">
        <Text class="text-[13px] leading-[18px] text-foreground">
          {`Your ${props.target} checkout has uncommitted changes: ${outcome.files.join(", ")}. Commit or stash them, then approve again.`}
        </Text>
      </View>
    </Banner>
  );
}
