import { Text, View, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { ProjectId } from "../../generated";
import { Button, EmptyState, Panel } from "../../ui";
import { OnboardingScreen } from "./onboarding-screen";

export type OnboardEntryProps = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
};

/**
 * Project settings → General: start onboarding for an existing folder.
 */
export function OnboardEntry(props: OnboardEntryProps) {
  const open = signal(false);
  return (
    <If
      when={open()}
      else={
        <Panel testID="project-onboard-entry" class="p-4 gap-3">
          <View class="gap-1">
            <Text class="text-[13px] leading-[18px] font-medium text-foreground">
              Onboard this project
            </Text>
            <Text class="text-[12px] leading-[16px] text-fg-3">
              Scan repos, rules and .env key names, then review the proposed
              setup.
            </Text>
          </View>
          <Button
            label="Onboard this project"
            testID="project-onboard-start"
            class="self-start"
            onPress={() => open.set(true)}
          />
        </Panel>
      }
    >
      <OpenedOnboarding
        client={props.client}
        project={props.project}
        onClose={() => open.set(false)}
      />
    </If>
  );
}

export type FeedOnboardEmptyProps = {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly offerOnboard: boolean;
};

/**
 * Empty feed: keep the coordinator prompt, and offer onboarding when asked.
 */
export function FeedOnboardEmpty(props: FeedOnboardEmptyProps) {
  const open = signal(false);
  return (
    <If
      when={open()}
      else={
        <EmptyState
          testID="feed-empty"
          title="Send a message to start the coordinator"
          description="The Feed works with zero agents. The first message starts the coordinator."
          action={
            props.offerOnboard ? (
              <Button
                label="Onboard this project"
                testID="feed-onboard-start"
                onPress={() => open.set(true)}
              />
            ) : undefined
          }
        />
      }
    >
      <OpenedOnboarding
        client={props.client}
        project={props.project}
        onClose={() => open.set(false)}
      />
    </If>
  );
}

function OpenedOnboarding(props: {
  readonly client: DaemonClient;
  readonly project: ProjectId;
  readonly onClose: () => void;
}) {
  return (
    <OnboardingScreen
      client={props.client}
      project={props.project}
      onClose={props.onClose}
    />
  );
}
