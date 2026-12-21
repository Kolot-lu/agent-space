import type {
  ChangesetDto,
  McpServerViewDto,
  McpServerWriteDto,
  McpTransportDto,
  RoleFilterDto,
} from "../../generated";

export const BUILTIN_KAS_ID = "kas";

export type McpTableRow = {
  readonly id: string;
  readonly name: string;
  readonly transport: string;
  readonly roles: RoleFilterDto;
  readonly enabled: boolean;
  readonly builtin: boolean;
  readonly repo: boolean;
  readonly missingSecret: boolean;
  readonly missingSecretName: string | null;
};

export type PendingMcpRequest = {
  readonly changesetId: string;
  readonly name: string;
  readonly roles: string;
  readonly reason: string;
};

/** Built-in `kas` row, then stored and repo servers. */
export function tableRows(servers: readonly McpServerViewDto[]): McpTableRow[] {
  return [builtinRow(), ...servers.map(viewRow)];
}

export function transportLabel(transport: McpTransportDto): string {
  return transport.type === "stdio" ? "stdio" : "http";
}

export function rolesLabel(roles: RoleFilterDto): string {
  if (roles.type === "all") {
    return "all";
  }
  return roles.roles.join(", ");
}

export function enabledLabel(row: McpTableRow): string {
  if (row.builtin) {
    return "Required";
  }
  if (row.missingSecret) {
    return "Off · secret needed";
  }
  if (row.repo) {
    return row.enabled ? "On · from the repo" : "Off · from the repo";
  }
  return row.enabled ? "On" : "Off";
}

export function pendingMcpRequests(
  sheets: readonly ChangesetDto[],
): PendingMcpRequest[] {
  return pendingAddRequests(sheets, "add_mcp_server");
}

/** Pending coordinator add items of one changeset kind. */
export function pendingAddRequests(
  sheets: readonly ChangesetDto[],
  kind: "add_mcp_server" | "add_skill",
): PendingMcpRequest[] {
  const rows: PendingMcpRequest[] = [];
  for (const sheet of sheets) {
    if (sheet.author.type !== "agent") {
      continue;
    }
    for (const item of sheet.items) {
      if (item.status !== "pending" || item.kind.type !== kind) {
        continue;
      }
      if (item.kind.type !== "add_mcp_server" && item.kind.type !== "add_skill") {
        continue;
      }
      rows.push({
        changesetId: sheet.id,
        name: item.kind.input.name,
        roles: rolesLabel(item.kind.input.roles),
        reason: sheet.reason,
      });
    }
  }
  return rows;
}

export function viewWriteInput(
  server: McpServerViewDto,
  roles: RoleFilterDto,
): McpServerWriteDto {
  if (server.transport.type === "stdio") {
    return {
      name: server.name,
      transport: {
        type: "stdio",
        command: server.transport.command,
        args: [...server.transport.args],
        env: server.transport.env.map((binding) => ({ name: binding.name })),
      },
      roles,
    };
  }
  return {
    name: server.name,
    transport: {
      type: "http",
      url: server.transport.url,
      headers: server.transport.headers.map((binding) => ({
        name: binding.name,
      })),
    },
    roles,
  };
}

function builtinRow(): McpTableRow {
  return {
    id: BUILTIN_KAS_ID,
    name: "kas",
    transport: "stdio",
    roles: { type: "all" },
    enabled: true,
    builtin: true,
    repo: false,
    missingSecret: false,
    missingSecretName: null,
  };
}

function viewRow(server: McpServerViewDto): McpTableRow {
  return {
    id: server.id,
    name: server.name,
    transport: transportLabel(server.transport),
    roles: server.roles,
    enabled: server.enabled,
    builtin: false,
    repo: server.source.type === "repo",
    missingSecret: server.missing_secret,
    missingSecretName: server.missing_secret_name ?? null,
  };
}
