import { Scroll, Text, View } from "nsh";
import type { DaemonClient } from "../../../api";
import type { Project } from "../../../generated";
import { EmptyState, LoadingIndicator } from "../../../ui";
import { createIntegrationsController } from "./integrations-controller";
import { IntegrationsOptions } from "./integrations-options";
import { IntegrationsPrs } from "./integrations-prs";
import { ProviderCard } from "./provider-card";

export type IntegrationsScreenProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly onOpenSecrets?: () => void;
};

/** Project settings → Integrations. */
export function IntegrationsScreen(props: IntegrationsScreenProps) {
  const controller = createIntegrationsController(props.client, props.project);
  const connected = () => controller.view()?.settings.connection != null;
  return (
    <View testID="integrations-screen" class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-5">
        <View class="w-full max-w-[1040px] gap-4">
          <View class="gap-1">
            <Text class="text-[20px] leading-[26px] font-semibold text-foreground">
              Integrations
            </Text>
            <Text class="text-[13px] leading-[18px] text-muted-foreground">
              Connect code hosts so tasks, pull requests and CI stay in sync.
            </Text>
          </View>
          <If when={controller.loading() && controller.view() == null}>
            <LoadingIndicator label="Loading integrations" />
          </If>
          <If when={controller.error()}>
            {(message) => (
              <EmptyState
                title="Could not load integrations"
                description={message()}
                testID="integrations-load-error"
              />
            )}
          </If>
          <If when={controller.view() != null}>
            <View class="flex-row flex-wrap gap-3">
              <ProviderCard
                kind="github"
                controller={controller}
                onOpenSecrets={props.onOpenSecrets}
              />
              <ProviderCard
                kind="gitlab"
                controller={controller}
                onOpenSecrets={props.onOpenSecrets}
              />
            </View>
            <If when={connected()}>
              <IntegrationsOptions
                controller={controller}
                projectName={props.project.name}
              />
              <If when={controller.actionError() != null}>
                <Text testID="integrations-action-error" class="text-[13px] text-destructive">
                  {controller.actionError() ?? ""}
                </Text>
              </If>
              <IntegrationsPrs controller={controller} />
            </If>
          </If>
        </View>
      </Scroll>
    </View>
  );
}
