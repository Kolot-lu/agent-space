import { View } from "nsh";
import type { RoleFilterDto } from "../../generated";
import { Chip } from "../../ui";

export type McpRoleEditorProps = {
  readonly serverId: string;
  readonly roles: RoleFilterDto;
  readonly available: readonly string[];
  readonly editable: boolean;
  readonly onChange: (roles: RoleFilterDto) => void;
  /** testID prefix. Defaults to `mcp-roles`. */
  readonly testPrefix?: string;
};

/** Role chips for one MCP server or skill. Pressing a chip toggles that role. */
export function McpRoleEditor(props: McpRoleEditorProps) {
  const selected = () =>
    props.roles.type === "all" ? props.available : props.roles.roles;
  const allOn = () => props.roles.type === "all";
  const prefix = () => props.testPrefix ?? "mcp-roles";

  return (
    <View class="flex-row flex-wrap gap-1" testID={`${prefix()}-${props.serverId}`}>
      <Chip
        label="all"
        selected={allOn()}
        testID={`${prefix()}-${props.serverId}-all`}
        onPress={
          props.editable
            ? () => props.onChange({ type: "all" })
            : undefined
        }
      />
      <Each of={props.available} key={(role: string) => role}>
        {(role) => (
          <Chip
            label={role()}
            selected={!allOn() && selected().includes(role())}
            testID={`${prefix()}-${props.serverId}-${role()}`}
            onPress={
              props.editable
                ? () => props.onChange(toggleRole(props.roles, role(), props.available))
                : undefined
            }
          />
        )}
      </Each>
    </View>
  );
}

function toggleRole(
  current: RoleFilterDto,
  role: string,
  available: readonly string[],
): RoleFilterDto {
  const selected =
    current.type === "all" ? [...available] : [...current.roles];
  const next = selected.includes(role)
    ? selected.filter((item) => item !== role)
    : [...selected, role];
  if (next.length === 0 || next.length === available.length) {
    return { type: "all" };
  }
  return { type: "roles", roles: next };
}
