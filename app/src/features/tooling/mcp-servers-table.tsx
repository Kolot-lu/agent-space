import { Text, View } from "nsh";
import { Button, Chip, Panel, Switch } from "../../ui";
import { enabledLabel, rolesLabel, type McpTableRow } from "./mcp-copy";
import type { McpController } from "./mcp-controller";
import { McpRoleEditor } from "./mcp-role-editor";

export type McpServersTableProps = {
  readonly controller: McpController;
  readonly onOpenSecrets?: () => void;
};

/** MCP servers table: name, transport, roles, enabled. */
export function McpServersTable(props: McpServersTableProps) {
  const controller = props.controller;
  return (
    <Panel testID="mcp-servers-table" class="overflow-hidden">
      <View class="flex-row items-center px-3.5 py-2 border-b border-border gap-3">
        <Text class="flex-[3] min-w-0 text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Name
        </Text>
        <Text class="w-[88px] flex-none text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Transport
        </Text>
        <Text class="flex-[3] min-w-0 text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Roles
        </Text>
        <Text class="w-[340px] flex-none text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Enabled
        </Text>
      </View>
      <Each of={controller.rows()} key={(row: McpTableRow) => row.id}>
        {(row) => (
          <McpServerRow
            row={row()}
            controller={controller}
            onOpenSecrets={props.onOpenSecrets}
          />
        )}
      </Each>
    </Panel>
  );
}

function McpServerRow(props: {
  readonly row: McpTableRow;
  readonly controller: McpController;
  readonly onOpenSecrets?: () => void;
}) {
  const row = props.row;
  const editable = () => !row.builtin && !row.repo;
  return (
    <View
      testID={`mcp-row-${row.id}`}
      class="flex-row items-center px-3.5 py-2 border-b border-border gap-3"
    >
      <View class="flex-[3] flex-row items-center gap-1.5 min-w-0">
        <Text class="text-[13px] leading-[18px] text-foreground">{row.name}</Text>
        <If when={row.builtin}>
          <Chip label="built-in" testID={`mcp-row-${row.id}-builtin`} />
        </If>
        <If when={row.repo}>
          <Chip label="from the repo" testID={`mcp-row-${row.id}-repo`} />
        </If>
      </View>
      <Text class="w-[88px] flex-none font-mono text-[12px] text-muted-foreground">
        {row.transport}
      </Text>
      <View class="flex-[3] min-w-0">
        <If
          when={editable()}
          else={
            <Text class="text-[12px] text-muted-foreground">
              {rolesLabel(row.roles)}
            </Text>
          }
        >
          <McpRoleEditor
            serverId={row.id}
            roles={row.roles}
            available={props.controller.roles()}
            editable={true}
            onChange={(roles) => {
              void props.controller.saveRoles(row.id, roles);
            }}
          />
        </If>
      </View>
      <View class="w-[340px] flex-none gap-1">
        <View class="flex-row items-center gap-2">
          <Switch
            checked={row.missingSecret ? false : row.enabled}
            disabled={!editable() || row.missingSecret}
            accessibilityLabel={`${row.name} enabled`}
            testID={`mcp-row-${row.id}-enabled`}
            onChange={(enabled) => {
              void props.controller.toggle(row.id, enabled);
            }}
          />
          <Text class="flex-1 min-w-0 text-[12px] text-muted-foreground">
            {enabledLabel(row)}
          </Text>
          <If when={editable()}>
            <Button
              label="Remove"
              size="sm"
              variant="ghost"
              testID={`mcp-row-${row.id}-remove`}
              onPress={() => props.controller.askRemove(row.id)}
            />
          </If>
        </View>
        <If when={row.missingSecretName}>
          {(secretName) => (
            <View class="flex-row items-center gap-1.5 min-w-0">
              <Text
                testID={`mcp-row-${row.id}-missing-secret`}
                class="flex-1 min-w-0 font-mono text-[11px] text-muted-foreground"
                style={{ numberOfLines: 1 }}
              >
                {secretName()}
              </Text>
              <Button
                label="Secrets"
                size="sm"
                variant="link"
                testID={`mcp-row-${row.id}-secrets`}
                accessibilityLabel={`Open Secrets for ${secretName()}`}
                onPress={() => props.onOpenSecrets?.()}
              />
            </View>
          )}
        </If>
      </View>
    </View>
  );
}
