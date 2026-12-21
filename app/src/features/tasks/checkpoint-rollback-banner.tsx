import { Text, View } from "nsh";
import type { RollbackOutcome } from "../../generated";
import { Banner } from "../../ui";

export type CheckpointRollbackBannerProps = {
  readonly outcome: RollbackOutcome;
  readonly agentName: string;
};

/** Result banner after a successful rollback. */
export function CheckpointRollbackBanner(props: CheckpointRollbackBannerProps) {
  return (
    <Banner
      tone="info"
      icon="check-circle"
      testID="checkpoints-rollback-result"
      class="rounded-(--radius) border border-border"
    >
      <View class="gap-1">
        <Text class="text-[13px] leading-[18px] text-foreground">
          {`Rolled back. Backup saved as “${props.outcome.backup.label}”.`}
        </Text>
        <If when={props.outcome.paused_agent}>
          <Text
            testID="checkpoints-paused-note"
            class="text-[13px] leading-[18px] text-foreground"
          >
            {`${props.agentName} is paused — resume it when ready.`}
          </Text>
        </If>
        <If when={(props.outcome.untouched?.length ?? 0) > 0}>
          <Text
            testID="checkpoints-untouched-note"
            class="text-[13px] leading-[18px] text-muted-foreground"
          >
            {`Untouched: ${(props.outcome.untouched ?? []).join(", ")}.`}
          </Text>
        </If>
      </View>
    </Banner>
  );
}
