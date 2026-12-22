import { cleanup, signal } from "nsh";
import {
  errorMessage,
  getProjectSettings,
  listAgents,
  listChangesets,
  listSecretUses,
  listSecrets,
  revealSecret,
  type DaemonClient,
} from "../../api";
import type {
  Agent,
  ChangesetDto,
  EnvFindingDto,
  Project,
  SecretDto,
  SecretScopeDto,
  SecretUseDto,
} from "../../generated";
import { REVEAL_HIDE_MS } from "./secrets-copy";
import { createSecretGrantActions } from "./secrets-grant-actions";
import { createSecretMutations } from "./secrets-mutate";
import { grantRequests } from "./secrets-grants";
import { runGuardedLoad } from "../settings/guarded-load";

export type SecretGrantRequest = {
  readonly changesetId: string;
  readonly index: number;
  readonly secret: string;
  readonly name: string;
  readonly agentId: string | null;
  readonly agentName: string;
  readonly agentRole: string;
  readonly reason: string;
};

export type SecretsTab = "secrets" | "audit";

export type SecretsController = ReturnType<typeof createSecretsController>;

/** Secrets list, import, audit, reveal timer and grant requests. */
export function createSecretsController(client: DaemonClient, project: Project) {
  const secrets = signal<SecretDto[]>([]);
  const uses = signal<SecretUseDto[]>([]);
  const agents = signal<Agent[]>([]);
  const roles = signal<string[]>([]);
  const findings = signal<EnvFindingDto[]>([]);
  const requests = signal<SecretGrantRequest[]>([]);
  const loading = signal(true);
  const error = signal<string | null>(null);
  const actionError = signal<string | null>(null);
  const tab = signal<SecretsTab>("secrets");
  const revealed = signal<Record<string, string>>({});
  const filterSecret = signal("all");
  const filterAgent = signal("all");
  const importOpen = signal(false);
  const editor = signal<"add" | "edit" | "rotate" | "delete" | null>(null);
  const editingId = signal<string | null>(null);
  const affected = signal<{ secret: string; runs: string[] } | null>(null);
  const requestResult = signal<string | null>(null);
  let alive = true;
  const hideTimers = new Map<string, ReturnType<typeof setTimeout>>();

  const repoName = (id: string): string =>
    project.repos.find((repo) => repo.id === id)?.name ?? "repo";

  const reload = (): Promise<void> =>
    runGuardedLoad({ alive: () => alive, loading, error }, async () => {
      const [nextSecrets, nextUses, nextAgents, sheets, settings] =
        await Promise.all([
          listSecrets(client, project.id),
          listSecretUses(client, project.id, 100),
          listAgents(client, project.id),
          listChangesets(client, project.id, true, 50),
          getProjectSettings(client, project.id, "roles"),
        ]);
      if (!alive) {
        return;
      }
      secrets.set(nextSecrets);
      uses.set(nextUses);
      agents.set(nextAgents);
      roles.set((settings.roles ?? []).map((row) => row.role));
      requests.set(grantRequests(sheets, nextAgents));
    });

  const hide = (id: string): void => {
    const next = { ...revealed() };
    delete next[id];
    revealed.set(next);
    const timer = hideTimers.get(id);
    if (timer != null) {
      clearTimeout(timer);
      hideTimers.delete(id);
    }
  };

  const unsub = client.subscribe((event) => {
    if (
      (event.type === "secrets_changed" && event.project_id === project.id) ||
      (event.type === "secret_used" && event.project === project.id) ||
      event.type === "changeset_changed"
    ) {
      void reload();
    }
  });
  cleanup(() => {
    alive = false;
    unsub();
    for (const timer of hideTimers.values()) {
      clearTimeout(timer);
    }
  });
  void reload();

  return {
    secrets,
    uses,
    agents,
    roles,
    findings,
    requests,
    loading,
    error,
    actionError,
    tab,
    revealed,
    filterSecret,
    filterAgent,
    importOpen,
    editor,
    editingId,
    affected,
    requestResult,
    repoName,
    reload,
    openAdd: () => {
      editingId.set(null);
      editor.set("add");
    },
    openEdit: (id: string) => {
      editingId.set(id);
      editor.set("edit");
    },
    openRotate: (id: string) => {
      editingId.set(id);
      editor.set("rotate");
    },
    openDelete: (id: string) => {
      editingId.set(id);
      editor.set("delete");
    },
    closeEditor: () => {
      editor.set(null);
      editingId.set(null);
    },
    dismissAffected: () => affected.set(null),
    reveal: async (id: string) => {
      actionError.set(null);
      try {
        const value = await revealSecret(client, id);
        revealed.set({ ...revealed(), [id]: value });
        const previous = hideTimers.get(id);
        if (previous != null) {
          clearTimeout(previous);
        }
        hideTimers.set(
          id,
          setTimeout(() => hide(id), REVEAL_HIDE_MS),
        );
      } catch (caught) {
        actionError.set(errorMessage(caught));
      }
    },
    hide,
    closeImport: () => importOpen.set(false),
    ...createSecretMutations(client, project.id, {
      editor,
      editingId,
      affected,
      setFindings: (rows) => findings.set(rows),
      setImportOpen: (open) => importOpen.set(open),
      setEditor: (mode) => editor.set(mode),
      setAffected: (next) => affected.set(next),
      setError: (text) => actionError.set(text),
      reload,
    }),
    ...createSecretGrantActions(client, project.id, {
      setResult: (text) => requestResult.set(text),
      setError: (text) => actionError.set(text),
      reload,
    }),
  };
}
