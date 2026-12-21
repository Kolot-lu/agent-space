import { signal } from "nsh";
import { createDaemonClient, type DaemonClient } from "../../api";
import { PROTOCOL_VERSION } from "../../api/constants";
import { FakeWebSocket } from "../../api/fake-socket";
import type {
  ChangesetDto,
  Command,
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
  const socket = new FakeWebSocket({ autoOpen: true });
  const ready = signal(false);
  const commandLog = signal("");
  const servers = signal<McpServerViewDto[]>([
    storedPostgres(),
    storedGithubMissing(),
    repoSentry(),
  ]);
  let pending: ChangesetDto[] =
    options?.pending === false ? [] : [pendingPlaywrightRequest()];
  const client = createDaemonClient({
    token: "mcp-harness",
    autoReconnect: false,
    createSocket: () => socket as unknown as WebSocket,
  });
  socket.send = (payload: string) => {
    handle(payload);
  };

  function handle(payload: string): void {
    const message = JSON.parse(payload) as {
      command?: Command;
      id?: number;
      type?: string;
    };
    if (message.type === "hello") {
      queueMicrotask(() => {
        socket.simulateMessage(
          JSON.stringify({
            daemon_version: "mcp-harness",
            protocol_version: PROTOCOL_VERSION,
            type: "welcome",
          }),
        );
        ready.set(true);
      });
      return;
    }
    if (message.type === "request" && message.id != null && message.command) {
      commandLog.update((prev) =>
        prev === ""
          ? JSON.stringify(message.command)
          : `${prev}\n${JSON.stringify(message.command)}`,
      );
      reply(message.id, answer(message.command));
    }
  }

  function answer(command: Command): CommandOutput {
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
      case "add_mcp_servers_from_json":
        servers.set([...servers(), jsonAdded()]);
        return { type: "mcp_json_added", moved: ["SENTRY_AUTH_TOKEN"] };
      case "approve_change":
      case "reject_change": {
        const sheet = pending.find((item) => item.id === command.id);
        pending = pending.filter((item) => item.id !== command.id);
        return {
          type: "changeset",
          changeset: sheet ?? pendingPlaywrightRequest(),
        };
      }
      default:
        return { type: "done" };
    }
  }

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

  function reply(id: number, output: CommandOutput): void {
    queueMicrotask(() => {
      socket.simulateMessage(
        JSON.stringify({
          id,
          outcome: { output, status: "success" },
          type: "response",
        }),
      );
    });
  }

  function later(event: Event): void {
    queueMicrotask(() => {
      socket.simulateMessage(JSON.stringify({ event, type: "event" }));
    });
  }

  client.start();
  return {
    client,
    ready: () => ready(),
    commandLog: () => commandLog(),
    emit: later,
    servers: () => servers(),
    setServers: servers.set,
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
