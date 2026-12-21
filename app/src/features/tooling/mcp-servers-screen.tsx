import { Text, View } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { SegmentedControl } from "../../ui";
import { SettingsPage } from "../settings/settings-page";
import { McpAddCatalog } from "./mcp-add-catalog";
import { McpAddJson } from "./mcp-add-json";
import { createMcpController } from "./mcp-controller";
import { McpRemoveDialog } from "./mcp-remove-dialog";
import { McpRequestBanner } from "./mcp-request-banner";
import { McpServersTable } from "./mcp-servers-table";
import type { PendingMcpRequest } from "./mcp-copy";
import { ToolingLoad } from "./tooling-load";

export type McpServersScreenProps = {
  readonly client: DaemonClient;
  readonly project: Project;
  /** Opens the project Secrets screen. Same callback pattern as Memory. */
  readonly onOpenSecrets?: () => void;
};

/** Project settings → MCP servers. */
export function McpServersScreen(props: McpServersScreenProps) {
  const controller = createMcpController(props.client, props.project.id);
  return (
    <SettingsPage
      testID="mcp-servers-screen"
      title="MCP servers"
      titleTestID="mcp-servers-title"
      subtitle="Tools agents can call. Assign each server to roles."
    >
      <ToolingLoad
        loading={controller.loading}
        error={controller.error}
        loadingLabel="Loading MCP servers"
        errorTitle="Could not load MCP servers"
      >
        <View class="gap-4">
          <Each
            of={controller.requests()}
            key={(request: PendingMcpRequest) => request.changesetId}
          >
            {(request) => (
              <McpRequestBanner
                request={request()}
                controller={controller}
              />
            )}
          </Each>
          <McpServersTable
            controller={controller}
            onOpenSecrets={props.onOpenSecrets}
          />
          <View class="gap-2.5">
            <View class="flex-row items-center gap-2.5">
              <Text class="flex-1 text-[15px] leading-[20px] font-semibold text-foreground">
                Add server
              </Text>
              <SegmentedControl
                testID="mcp-add-tabs"
                accessibilityLabel="Add server"
                value={controller.addTab()}
                onChange={controller.setAddTab}
                options={[
                  { value: "catalog", label: "From catalog" },
                  { value: "json", label: "Paste JSON" },
                ]}
              />
            </View>
            <If when={controller.addTab() === "catalog"}>
              <McpAddCatalog controller={controller} />
            </If>
            <If when={controller.addTab() === "json"}>
              <McpAddJson controller={controller} />
            </If>
          </View>
        </View>
      </ToolingLoad>
      <McpRemoveDialog controller={controller} />
    </SettingsPage>
  );
}
