import { cleanup, signal } from "nsh";
import {
  disconnectForge,
  errorMessage,
  getForge,
  listSecrets,
  listTasks,
  onForgeChanged,
  setForge,
  verifyForge,
  type DaemonClient,
} from "../../../api";
import type {
  ForgeKindDto,
  ForgeSettingsDto,
  ForgeViewDto,
  Project,
  RepoId,
  SecretDto,
  SecretId,
  Task,
} from "../../../generated";
import { runGuardedLoad } from "../guarded-load";
import {
  withImportLabel,
  withOverride,
  withToggle,
  upsertLink,
  type ToggleKey,
} from "./integrations-model";

export type IntegrationsController = {
  readonly view: () => ForgeViewDto | null;
  readonly tasks: () => readonly Task[];
  readonly secrets: () => readonly SecretDto[];
  /** Token scopes the forge reported; null until verified. */
  readonly scopes: () => readonly string[] | null;
  readonly loading: () => boolean;
  readonly error: () => string | null;
  /** True while a connect request is in flight. */
  readonly connecting: () => boolean;
  readonly actionError: () => string | null;
  readonly connect: (
    kind: ForgeKindDto,
    apiBase: string,
    token: SecretId,
  ) => Promise<boolean>;
  readonly disconnect: () => Promise<void>;
  readonly toggle: (key: ToggleKey, value: boolean) => Promise<void>;
  readonly saveImportLabel: (label: string | null) => Promise<void>;
  readonly saveOverride: (repo: RepoId, slug: string) => Promise<void>;
  readonly reload: () => Promise<void>;
};

/** Loads the forge view, tasks and secrets; keeps the view live. */
export function createIntegrationsController(
  client: DaemonClient,
  project: Project,
): IntegrationsController {
  const view = signal<ForgeViewDto | null>(null);
  const tasks = signal<Task[]>([]);
  const secrets = signal<SecretDto[]>([]);
  const scopes = signal<string[] | null>(null);
  const loading = signal(true);
  const error = signal<string | null>(null);
  const connecting = signal(false);
  const actionError = signal<string | null>(null);
  let alive = true;

  const verify = async (next: ForgeViewDto): Promise<void> => {
    if (next.settings.connection == null) {
      scopes.set(null);
      return;
    }
    try {
      scopes.set([...(await verifyForge(client, project.id)).scopes]);
    } catch {
      scopes.set(null);
    }
  };

  const reload = (): Promise<void> =>
    runGuardedLoad({ alive: () => alive, loading, error }, async () => {
      const [next, nextTasks, nextSecrets] = await Promise.all([
        getForge(client, project.id),
        listTasks(client, project.id),
        listSecrets(client, project.id),
      ]);
      if (!alive) {
        return;
      }
      view.set(next);
      tasks.set(nextTasks);
      secrets.set(nextSecrets);
      await verify(next);
    });

  const save = async (
    settings: ForgeSettingsDto,
    verifyAfter = false,
  ): Promise<boolean> => {
    actionError.set(null);
    try {
      const next = await setForge(client, project.id, settings);
      view.set(next);
      if (verifyAfter) {
        await verify(next);
      }
      return true;
    } catch (caught) {
      actionError.set(errorMessage(caught));
      return false;
    }
  };
  const current = (): ForgeSettingsDto | null => view()?.settings ?? null;
  const change = async (
    edit: (settings: ForgeSettingsDto) => ForgeSettingsDto,
  ): Promise<void> => {
    const settings = current();
    if (settings != null) {
      await save(edit(settings));
    }
  };

  const stopLinks = onForgeChanged(client, (id, link) => {
    const base = view();
    if (id === project.id && base != null) {
      view.set(upsertLink(base, link));
    }
  });
  const stopProject = client.subscribe((event) => {
    if (event.type === "project_saved" && event.project.id === project.id) {
      void reload();
    }
  });
  cleanup(() => {
    alive = false;
    stopLinks();
    stopProject();
  });
  void reload();

  return {
    view,
    tasks,
    secrets,
    scopes,
    loading,
    error,
    connecting,
    actionError,
    reload,
    connect: async (kind, apiBase, token) => {
      const base = current();
      if (base == null) {
        return false;
      }
      connecting.set(true);
      try {
        return await save(
          { ...base, connection: { kind, api_base: apiBase.trim(), token } },
          true,
        );
      } finally {
        connecting.set(false);
      }
    },
    disconnect: async () => {
      actionError.set(null);
      try {
        view.set(await disconnectForge(client, project.id));
        scopes.set(null);
      } catch (caught) {
        actionError.set(errorMessage(caught));
      }
    },
    toggle: (key, value) => change((settings) => withToggle(settings, key, value)),
    saveImportLabel: (label) => change((settings) => withImportLabel(settings, label)),
    saveOverride: (repo, slug) => change((settings) => withOverride(settings, repo, slug)),
  };
}
