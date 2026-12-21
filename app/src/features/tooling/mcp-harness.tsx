import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { Button } from "../../ui";
import { ProjectSettingsShell } from "../settings/project-settings-shell";
import { createMcpFakeClient } from "./mcp-fake-client";
import { MCP_JSON_SECRET, MCP_PROJECT } from "./mcp-fixtures";

const CATALOG_SECRET = "figd_catalog_secret_value";

export type McpHarnessMode = "settings" | "nav" | "json" | "shot";

/** Fake-daemon MCP settings harness. */
export function mountMcpHarness(mode: McpHarnessMode): void {
  function Harness() {
    const fake = createMcpFakeClient();
    const secretsOpened = signal(false);
    return (
      <View class="flex-1 bg-background">
        <If when={mode !== "shot"}>
          <View class="flex-row items-center gap-2 px-2 py-1 border-b border-border">
            <Button
              label="Reload tooling"
              size="sm"
              testID="mcp-harness-reload"
              onPress={() => {
                fake.setServers([
                  ...fake.servers(),
                  {
                    id: "added-live",
                    name: "added-live",
                    transport: {
                      type: "stdio",
                      command: "npx",
                      args: [],
                      env: [],
                    },
                    roles: { type: "all" },
                    enabled: true,
                    source: { type: "user" },
                    missing_secret: false,
                    missing_secret_name: undefined,
                  },
                ]);
                fake.emit({
                  type: "tooling_changed",
                  project: MCP_PROJECT.id,
                });
              }}
            />
            <Text
              testID="mcp-harness-log"
              class="flex-1 text-[11px] text-muted-foreground"
            >
              {visibleLog(fake.commandLog())}
            </Text>
            <If when={secretsOpened()}>
              <Text testID="mcp-secrets-opened">Secrets</Text>
            </If>
          </View>
        </If>
        <If when={fake.ready()}>
          <ProjectSettingsShell
            client={fake.client}
            project={MCP_PROJECT}
            initialSection={mode === "nav" ? "general" : "mcp"}
            onOpenSecrets={() => secretsOpened.set(true)}
          />
        </If>
      </View>
    );
  }

  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}

function visibleLog(log: string): string {
  if (log === "") {
    return "no-command";
  }
  return log
    .replaceAll(MCP_JSON_SECRET, "***")
    .replaceAll(CATALOG_SECRET, "***");
}
