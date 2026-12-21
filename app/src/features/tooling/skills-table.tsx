import { Text, View } from "nsh";
import { Button, Chip, Panel } from "../../ui";
import { sourceIcon, sourceLabel, type SkillTableRow } from "./skills-copy";
import type { SkillsController } from "./skills-controller";
import { McpRoleEditor } from "./mcp-role-editor";

export type SkillsTableProps = {
  readonly controller: SkillsController;
};

/** Skills table: name, description, source, assigned roles. */
export function SkillsTable(props: SkillsTableProps) {
  const controller = props.controller;
  return (
    <Panel testID="skills-table" class="overflow-hidden">
      <View class="flex-row items-center px-3.5 py-2 border-b border-border gap-3">
        <Text class="w-[140px] flex-none text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Name
        </Text>
        <Text class="flex-[3] min-w-0 text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Description
        </Text>
        <Text class="w-[150px] flex-none text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Source
        </Text>
        <Text class="flex-[2] min-w-0 text-[11px] leading-[14px] font-semibold uppercase tracking-wide text-muted-foreground">
          Assigned roles
        </Text>
      </View>
      <Each of={controller.rows()} key={(row: SkillTableRow) => row.name}>
        {(row) => <SkillRow row={row()} controller={controller} />}
      </Each>
    </Panel>
  );
}

function SkillRow(props: {
  readonly row: SkillTableRow;
  readonly controller: SkillsController;
}) {
  const row = props.row;
  return (
    <View
      testID={`skills-row-${row.name}`}
      class="flex-row items-center px-3.5 py-2 border-b border-border gap-3"
    >
      <View class="w-[140px] flex-none flex-row items-center gap-1.5 min-w-0">
        <Text class="text-[13px] leading-[18px] text-foreground">{row.name}</Text>
        <If when={row.global}>
          <Chip label="global" testID={`skills-row-${row.name}-global`} />
        </If>
      </View>
      <Text
        class="flex-[3] min-w-0 text-[12px] leading-[16px] text-muted-foreground"
        style={{ numberOfLines: 2 }}
      >
        {row.description}
      </Text>
      <View class="w-[150px] flex-none">
        <Chip
          label={sourceLabel(row.source)}
          icon={sourceIcon(row.source)}
          testID={`skills-row-${row.name}-source`}
        />
      </View>
      <View class="flex-[2] min-w-0 gap-1">
        <McpRoleEditor
          serverId={row.name}
          testPrefix="skills-roles"
          roles={row.roles}
          available={props.controller.roles()}
          editable={!row.global}
          onChange={(roles) => {
            void props.controller.saveRoles(row.name, roles);
          }}
        />
        <View class="flex-row items-center gap-1">
          <Button
            label="Refresh"
            size="sm"
            variant="ghost"
            icon="refresh"
            testID={`skills-row-${row.name}-refresh`}
            onPress={() => {
              void props.controller.refresh(row.name);
            }}
          />
          <Button
            label="Remove"
            size="sm"
            variant="ghost"
            testID={`skills-row-${row.name}-remove`}
            onPress={() => props.controller.askRemove(row.name)}
          />
        </View>
      </View>
    </View>
  );
}
