import { Text, View, signal } from "nsh";
import type { DaemonClient } from "../../../api";
import type { ProjectId } from "../../../generated";
import { Button, Panel } from "../../../ui";
import { OnboardingScreen } from "../../changesets";

/**
 * Project settings → General: onboarding card that stays visible while the
 * scan / review panel is open below it (the panel has a bounded height).
 */
export function OnboardSection(props: {
  readonly client: DaemonClient;
  readonly project: ProjectId;
}) {
  const open = signal(false);
  return (
    <View class="gap-3">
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
          label={open() ? "Hide onboarding" : "Onboard this project"}
          testID="project-onboard-start"
          class="self-start"
          onPress={() => open.set(!open())}
        />
      </Panel>
      <If when={open()}>
        <View
          testID="project-onboard-panel"
          class="h-[560px] rounded-(--radius-panel) border border-border overflow-hidden"
        >
          <OnboardingScreen
            client={props.client}
            project={props.project}
            onClose={() => open.set(false)}
          />
        </View>
      </If>
    </View>
  );
}
