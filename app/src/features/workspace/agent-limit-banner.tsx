import { Text, View, signal } from "nsh";
import { errorMessage, resumeAgentNow, type DaemonClient } from "../../api";
import type { Agent, LimitState } from "../../generated";
import { Banner, Button } from "../../ui";
import {
  limitBannerBody,
  limitBannerTitle,
  limitBannerWhen,
} from "./limit-copy";

export type AgentLimitBannerProps = {
  readonly agent: Agent;
  readonly limit: LimitState;
  readonly client: DaemonClient;
  readonly nowMs?: number;
  readonly disabled?: boolean;
};

/**
 * Sticky status strip above the composer while the agent waits on a limit.
 */
export function AgentLimitBanner(props: AgentLimitBannerProps) {
  const busy = signal(false);
  const error = signal<string | null>(null);

  async function onResume(): Promise<void> {
    if (busy() || props.disabled === true) {
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      await resumeAgentNow(props.client, props.agent.id);
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      busy.set(false);
    }
  }

  return (
    <View testID="agent-limit-banner-wrap" class="max-w-[900px]">
      <Banner
        testID="agent-limit-banner"
        tone="info"
        icon="clock"
        class="rounded-(--radius) border border-border bg-s-idle-bg border-b-border"
        accessibilityLabel={limitBannerTitle(props.agent.name, props.limit)}
        actions={
          <Button
            label="Resume now"
            size="sm"
            testID="agent-limit-resume"
            busy={busy()}
            disabled={props.disabled === true || busy()}
            onPress={() => void onResume()}
          />
        }
      >
        <View class="gap-0.5 min-w-0">
          <Text class="text-[13px] leading-[18px] text-foreground font-semibold">
            {`${limitBannerTitle(props.agent.name, props.limit)} · ${limitBannerWhen(props.limit, props.nowMs ?? Date.now())}`}
          </Text>
          <Text class="text-[12px] leading-[16px] text-muted-foreground">
            {limitBannerBody(props.limit)}
          </Text>
          <If when={error() != null && error() !== ""}>
            <Text
              testID="agent-limit-resume-error"
              class="text-[12px] leading-[16px] text-destructive"
            >
              {error()}
            </Text>
          </If>
        </View>
      </Banner>
    </View>
  );
}
