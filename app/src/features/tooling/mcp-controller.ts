import { signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import {
  addMcpServer,
  addMcpServersFromJson,
  listMcpCatalog,
  listMcpServers,
  parseMcpJson,
  removeMcpServer,
  setMcpServerEnabled,
  updateMcpServer,
} from "../../api/tooling";
import type {
  McpCatalogEntryDto,
  McpServerViewDto,
  McpServerWriteDto,
  ProjectId,
  RoleFilterDto,
} from "../../generated";
import {
  pendingMcpRequests,
  tableRows,
  viewWriteInput,
  type McpTableRow,
  type PendingMcpRequest,
} from "./mcp-copy";
import {
  bindToolingReload,
  changeActions,
  loadSettingsAndSheets,
  loadToolingPage,
} from "./tooling-reload";

export type McpAddTab = "catalog" | "json";

export type McpController = {
  readonly rows: () => McpTableRow[];
  readonly catalog: () => McpCatalogEntryDto[];
  readonly roles: () => string[];
  readonly requests: () => PendingMcpRequest[];
  readonly loading: () => boolean;
  readonly error: () => string | null;
  readonly addTab: () => McpAddTab;
  readonly jsonText: () => string;
  readonly jsonMoved: () => string | null;
  readonly jsonError: () => string | null;
  readonly catalogEnv: () => Record<string, string>;
  readonly catalogAsk: () => string | null;
  readonly removeId: () => string | null;
  readonly setAddTab: (tab: McpAddTab) => void;
  readonly setJsonText: (text: string) => void;
  readonly setCatalogEnv: (name: string, value: string) => void;
  readonly askCatalog: (id: string | null) => void;
  readonly askRemove: (id: string | null) => void;
  readonly toggle: (id: string, enabled: boolean) => Promise<void>;
  readonly saveRoles: (id: string, roles: RoleFilterDto) => Promise<void>;
  readonly confirmRemove: () => Promise<void>;
  readonly addFromCatalog: (id: string) => Promise<void>;
  readonly addFromJson: () => Promise<void>;
  readonly approve: (changesetId: string) => Promise<void>;
  readonly reject: (changesetId: string) => Promise<void>;
  readonly reload: () => Promise<void>;
};

/** Loads MCP settings and reloads on tooling or changeset events. */
export function createMcpController(
  client: DaemonClient,
  project: ProjectId,
): McpController {
  const servers = signal<McpServerViewDto[]>([]);
  const catalog = signal<McpCatalogEntryDto[]>([]);
  const roles = signal<string[]>([]);
  const requests = signal<PendingMcpRequest[]>([]);
  const loading = signal(true);
  const error = signal<string | null>(null);
  const addTab = signal<McpAddTab>("catalog");
  const jsonText = signal("");
  const jsonMoved = signal<string | null>(null);
  const jsonError = signal<string | null>(null);
  const catalogEnv = signal<Record<string, string>>({});
  const catalogAsk = signal<string | null>(null);
  const removeId = signal<string | null>(null);
  let alive = true;

  const reload = async (): Promise<void> => {
    await loadToolingPage(
      () =>
        Promise.all([
          listMcpServers(client, project),
          listMcpCatalog(client),
          loadSettingsAndSheets(client, project),
        ]),
      {
        alive: () => alive,
        error,
        loading,
        apply: ([nextServers, nextCatalog, [settings, sheets]]) => {
          servers.set(nextServers);
          catalog.set(nextCatalog);
          roles.set(settings.roles.map((role) => role.role));
          requests.set(pendingMcpRequests(sheets));
        },
      },
    );
  };

  bindToolingReload(client, project, reload, () => {
    alive = false;
  });

  return {
    rows: () => tableRows(servers()),
    catalog,
    roles,
    requests,
    loading,
    error,
    addTab,
    jsonText,
    jsonMoved,
    jsonError,
    catalogEnv,
    catalogAsk,
    removeId,
    setAddTab: addTab.set,
    setJsonText: jsonText.set,
    setCatalogEnv: (name, value) => {
      catalogEnv.set({ ...catalogEnv(), [name]: value });
    },
    askCatalog: catalogAsk.set,
    askRemove: removeId.set,
    toggle: async (id, enabled) => {
      await setMcpServerEnabled(client, project, id, enabled);
      await reload();
    },
    saveRoles: async (id, next) => {
      const current = servers().find((server) => server.id === id);
      if (current == null) {
        return;
      }
      await updateMcpServer(
        client,
        project,
        id,
        viewWriteInput(current, next),
      );
      await reload();
    },
    confirmRemove: async () => {
      const id = removeId();
      if (id == null) {
        return;
      }
      await removeMcpServer(client, project, id);
      removeId.set(null);
      await reload();
    },
    addFromCatalog: async (id) => {
      const entry = catalog().find((item) => item.id === id);
      if (entry == null) {
        return;
      }
      await addMcpServer(client, project, catalogWrite(entry, catalogEnv()));
      catalogAsk.set(null);
      catalogEnv.set({});
      await reload();
    },
    addFromJson: async () => {
      jsonError.set(null);
      jsonMoved.set(null);
      try {
        await parseMcpJson(client, project, jsonText());
        const moved = await addMcpServersFromJson(client, project, jsonText(), {
          type: "all",
        });
        jsonText.set("");
        jsonMoved.set(
          moved.length === 0
            ? "Added. No keys moved to the vault."
            : `Moved to the vault: ${moved.join(", ")}`,
        );
        await reload();
      } catch (caught) {
        jsonError.set(errorMessage(caught));
      }
    },
    ...changeActions(client, project, reload),
    reload,
  };
}

function catalogWrite(
  entry: McpCatalogEntryDto,
  values: Record<string, string>,
): McpServerWriteDto {
  if (entry.transport.type === "stdio") {
    return {
      name: entry.id,
      transport: {
        type: "stdio",
        command: entry.transport.command,
        args: [...entry.transport.args],
        env: entry.required_env.map((name) => ({
          name,
          value: values[name] ?? "",
        })),
      },
      roles: entry.roles_hint,
    };
  }
  return {
    name: entry.id,
    transport: {
      type: "http",
      url: entry.transport.url,
      headers: entry.required_env.map((name) => ({
        name,
        value: values[name] ?? "",
      })),
    },
    roles: entry.roles_hint,
  };
}
