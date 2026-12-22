import { Scroll, Text, View } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { Banner, Button, EmptyState, LoadingIndicator, Tabs } from "../../ui";
import { createSecretsController } from "./secrets-controller";
import { SECRETS_CALLOUT } from "./secrets-copy";
import { SecretsAudit } from "./secrets-audit";
import { SecretsEditor } from "./secrets-editor";
import { SecretsImport } from "./secrets-import";
import { SecretsList } from "./secrets-list";
import { SecretsRequest } from "./secrets-request";

export type SecretsScreenProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  readonly nowMs?: () => number;
};

/** Project settings → Secrets. */
export function SecretsScreen(props: SecretsScreenProps) {
  const controller = createSecretsController(props.client, props.project);
  const now = () => props.nowMs?.() ?? Date.now();
  return (
    <View testID="secrets-screen" class="flex-1 min-w-0 bg-background">
      <Scroll class="flex-1" contentClass="px-6 py-6">
        <View class="w-full max-w-[1040px] gap-3.5">
          <View class="flex-row items-start gap-3 flex-wrap">
            <View class="flex-1 min-w-[240px] gap-1">
              <Text
                testID="secrets-title"
                class="text-[20px] leading-[26px] font-semibold text-foreground"
              >
                Secrets
              </Text>
              <Text class="text-[13px] leading-[18px] text-muted-foreground">
                Credentials agents can use in commands, per repository and
                environment.
              </Text>
            </View>
            <Button
              label="Import from .env…"
              icon="file"
              testID="secrets-import-open"
              onPress={() => {
                void controller.openImport();
              }}
            />
            <Button
              label="Add secret"
              icon="plus"
              variant="primary"
              testID="secrets-add"
              onPress={controller.openAdd}
            />
          </View>
          <Banner tone="info" icon="shield" testID="secrets-callout">
            <Text class="flex-1 text-[13px] leading-[18px] text-foreground">
              {SECRETS_CALLOUT}
            </Text>
          </Banner>
          <SecretsRequest controller={controller} />
          <Tabs
            items={[
              {
                value: "secrets",
                label: `Secrets ${controller.secrets().length}`,
              },
              {
                value: "audit",
                label: `Audit ${controller.uses().length}`,
              },
            ]}
            value={controller.tab()}
            onChange={(value) =>
              controller.tab.set(value === "audit" ? "audit" : "secrets")
            }
            testID="secrets-tabs"
            accessibilityLabel="Secrets view"
          />
          <If when={controller.loading()}>
            <LoadingIndicator label="Loading secrets" />
          </If>
          <If when={controller.error()}>
            {(message) => (
              <EmptyState
                title="Could not load secrets"
                description={message()}
                testID="secrets-error"
              />
            )}
          </If>
          <If when={!controller.loading() && controller.error() == null}>
            <If when={controller.tab() === "secrets"}>
              <SecretsList
                controller={controller}
                project={props.project}
                nowMs={now()}
              />
            </If>
            <If when={controller.tab() === "audit"}>
              <SecretsAudit controller={controller} />
            </If>
          </If>
          <If when={controller.actionError()}>
            {(message) => (
              <Text
                testID="secrets-action-error"
                class="text-[13px] text-destructive"
              >
                {message()}
              </Text>
            )}
          </If>
        </View>
      </Scroll>
      <SecretsImport controller={controller} repoName={controller.repoName} />
      <SecretsEditor controller={controller} project={props.project} />
    </View>
  );
}
