import { Text, View } from "nsh";
import { Button } from "../../../ui";
import {
  mountToolingWindow,
  ToolingHarness,
} from "../../tooling/tooling-harness";
import {
  createIntegrationsFake,
  type IntegrationsFakeOptions,
} from "./integrations-fake-client";
import { FORGE_PROJECT, prLink } from "./integrations-fixtures";

export type IntegrationsHarnessMode =
  | "connected"
  | "not-connected"
  | "wrong-scopes"
  | "reject"
  | "no-secrets"
  | "shot"
  | "shot-not-connected"
  | "shot-wrong-scopes";

const OPTIONS: Record<IntegrationsHarnessMode, IntegrationsFakeOptions> = {
  connected: {},
  shot: {},
  "shot-not-connected": { connected: false },
  "shot-wrong-scopes": { scopes: ["read:user"] },
  "not-connected": { connected: false },
  "wrong-scopes": { scopes: ["read:user"] },
  reject: { connected: false, rejectConnect: "token rejected: bad credentials" },
  "no-secrets": { connected: false, noSecrets: true },
};

/** Fake-daemon Integrations harness inside the real project settings shell. */
export function mountIntegrationsHarness(mode: IntegrationsHarnessMode): void {
  function Harness() {
    const fake = createIntegrationsFake(OPTIONS[mode]);
    return (
      <ToolingHarness
        ready={fake.ready}
        client={fake.client}
        project={FORGE_PROJECT}
        initialSection="integrations"
        toolbar={
          mode.startsWith("shot") ? undefined : (
            <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border">
              <Button
                label="CI turns green"
                size="sm"
                testID="integrations-harness-ci"
                onPress={() =>
                  fake.emit({
                    type: "forge_changed",
                    project: FORGE_PROJECT.id,
                    link: {
                      ...prLink(38),
                      ci: { type: "success" },
                      synced_at: 99_000,
                    },
                  })
                }
              />
              <Button
                label="PR blocked"
                size="sm"
                testID="integrations-harness-block"
                onPress={() =>
                  fake.emit({
                    type: "forge_changed",
                    project: FORGE_PROJECT.id,
                    link: { ...prLink(42), blocked: "review required" },
                  })
                }
              />
              <Text testID="integrations-harness-log" class="flex-1 text-[11px] text-muted-foreground">
                {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
              </Text>
            </View>
          )
        }
      />
    );
  }
  mountToolingWindow(() => <Harness />);
}
