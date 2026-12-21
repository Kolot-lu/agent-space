import { signal } from "nsh";
import type { DaemonClient } from "../../api";
import type {
  ChangesetDto,
  CommandOutput,
  Event,
  McpServerViewDto,
  McpServerWriteDto,
} from "../../generated";
import {
  MCP_JSON_SECRET,
  mcpCatalog,
  mcpModelSettings,
  pendingPlaywrightRequest,
  repoSentry,
  storedGithubMissing,
  storedPostgres,
} from "./mcp-fixtures";
import { createToolingFake, settleChange } from "./tooling-fake";

export type McpFake = {
  readonly client: DaemonClient;
  readonly ready: () => boolean;
  readonly commandLog: () => string;
  readonly emit: (event: Event) => void;
  readonly servers: () => McpServerViewDto[];
  readonly setServers: (next: McpServerViewDto[]) => void;
};

/** In-memory MCP settings daemon for tests and screenshots. */
export function createMcpFakeClient(options?: {
  readonly pending?: boolean;
}): McpFake {
  const servers = signal<McpServerViewDto[]>([
    storedPostgres(),
    storedGithubMissing(),
    repoSentry(),
  ]);
  let pending: ChangesetDto[] =
    options?.pending === false ? [] : [pendingPlaywrightRequest()];
  const fake = createToolingFake("mcp-harness", (command) => {
    switch (command.type) {
      case "list_mcp_servers":
        return { type: "mcp_servers", servers: servers() };
      case "list_mcp_catalog":
        return { type: "mcp_catalog", entries: mcpCatalog() };
      case "get_model_settings":
        return { type: "model_settings", settings: mcpModelSettings() };
      case "list_changesets":
        return { type: "changesets", changesets: pending };
      case "set_mcp_server_enabled":
        return {
          type: "mcp_server",
          server: patch(command.id, { enabled: command.enabled }),
        };
      case "update_mcp_server":
        return {
          type: "mcp_server",
          server: patch(command.id, { roles: command.input.roles }),
        };
      case "remove_mcp_server":
        servers.set(servers().filter((row) => row.id !== command.id));
        return { type: "done" };
      case "add_mcp_server":
        servers.set([...servers(), fromWrite(command.input)]);
        return { type: "mcp_server", server: fromWrite(command.input) };
      case "parse_mcp_json":
        return parsedJson();
      case "add_mcp_servers_from_json":
        servers.set([...servers(), jsonAdded()]);
        return { type: "mcp_json_added", moved: ["SENTRY_AUTH_TOKEN"] };
      case "approve_change":
      case "reject_change": {
        const settled = settleChange(pending, command.id, pendingPlaywrightRequest());
        pending = settled.next;
        return settled.output;
      }
      default:
        return { type: "done" };
    }
  });

  function patch(
    id: string,
    next: Partial<McpServerViewDto>,
  ): McpServerViewDto {
    let found = servers()[0]!;
    servers.set(
      servers().map((row) => {
        if (row.id !== id) {
          return row;
        }
        found = { ...row, ...next };
        return found;
      }),
    );
    return found;
  }
  return {
    ...fake,
    servers: () => servers(),
    setServers: servers.set,
  };
}

function parsedJson(): CommandOutput {
  return {
    type: "mcp_json_parsed",
    parsed: {
      servers: [
        {
          name: "vaulted",
          transport: {
            type: "stdio",
            command: "npx",
            args: [],
            env: [{ name: "SENTRY_AUTH_TOKEN" }],
          },
          secret_keys: ["SENTRY_AUTH_TOKEN"],
        },
      ],
      vault_keys: ["SENTRY_AUTH_TOKEN"],
    },
  };
}

function fromWrite(input: McpServerWriteDto): McpServerViewDto {
  return {
    id: input.name,
    name: input.name,
    transport:
      input.transport.type === "stdio"
        ? {
            type: "stdio",
            command: input.transport.command,
            args: input.transport.args,
            env: input.transport.env.map((binding) => ({ name: binding.name })),
          }
        : {
            type: "http",
            url: input.transport.url,
            headers: input.transport.headers.map((binding) => ({
              name: binding.name,
            })),
          },
    roles: input.roles,
    enabled: true,
    source: { type: "user" },
    missing_secret: false,
    missing_secret_name: undefined,
  };
}

function jsonAdded(): McpServerViewDto {
  return {
    id: "vaulted",
    name: "vaulted",
    transport: {
      type: "stdio",
      command: "npx",
      args: [],
      env: [{ name: "SENTRY_AUTH_TOKEN", secret_name: "VAULTED_SENTRY_AUTH_TOKEN" }],
    },
    roles: { type: "all" },
    enabled: true,
    source: { type: "user" },
    missing_secret: false,
    missing_secret_name: undefined,
  };
}

export { MCP_JSON_SECRET };
