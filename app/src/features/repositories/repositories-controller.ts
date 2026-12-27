import { cleanup, signal } from "nsh";
import { FolderPicker } from "folder-picker";
import {
  addRepo,
  errorMessage,
  getProjectSettings,
  loadPrModeRepos,
  getRepoStatus,
  listAgents,
  listProjects,
  removeRepo,
  resetRepoAccess,
  setMergeChecks,
  setPrimaryRepo,
  setRepoAccess,
  type DaemonClient,
  type PrModeRepos,
} from "../../api";
import type {
  Project,
  ProjectRepo,
  RepoAccess,
  RepoId,
  RepoStatusDto,
} from "../../generated";

import { isTerminalAgentStatus } from "../workspace/agent-actions";
import { checksToDto, type MergeCheckDraft } from "./merge-checks";
import { runGuardedLoad } from "../settings/guarded-load";

export type PickRepoFolder = (title?: string) => Promise<string | null>;

export type RepositoriesController = {
  readonly project: () => Project;
  readonly repos: () => readonly ProjectRepo[];
  readonly roles: () => readonly string[];
  readonly statuses: () => Readonly<Record<string, RepoStatusDto>>;
  /** Host name per repository whose approvals open pull requests. */
  readonly prMode: () => PrModeRepos;
  readonly loading: () => boolean;
  readonly error: () => string | null;
  readonly actionError: () => string | null;
  readonly removeId: () => RepoId | null;
  readonly reload: () => Promise<void>;
  readonly add: () => Promise<void>;
  readonly askRemove: (repo: RepoId) => void;
  readonly cancelRemove: () => void;
  readonly confirmRemove: () => Promise<void>;
  /** Role of the last access change that agents already open do not have yet. */
  readonly restartRole: () => string | null;
  /** Sets what the role gets on the repository. */
  readonly setAccess: (repo: RepoId, role: string, access: RepoAccess) => Promise<void>;
  /** Forgets the role's choice on the repository, so the default applies. */
  readonly resetAccess: (repo: RepoId, role: string) => Promise<void>;
  readonly makePrimary: (repo: RepoId) => Promise<void>;
  readonly saveChecks: (
    repo: RepoId,
    drafts: readonly MergeCheckDraft[],
  ) => Promise<void>;
  readonly stop: () => void;
};

/** Loads repositories, role matrix and git status; reloads on project events. */
export function createRepositoriesController(
  client: DaemonClient,
  initial: Project,
  pickFolder?: PickRepoFolder,
): RepositoriesController {
  const pick =
    pickFolder ?? ((title?: string) => FolderPicker.pickFolder(title ?? null));
  const project = signal(initial);
  const roles = signal<string[]>([]);
  const statuses = signal<Record<string, RepoStatusDto>>({});
  const prMode = signal<PrModeRepos>(new Map());
  const loading = signal(true);
  const error = signal<string | null>(null);
  const actionError = signal<string | null>(null);
  const removeId = signal<RepoId | null>(null);
  const restartRole = signal<string | null>(null);
  let alive = true;

  const hasStartedAgents = async (role: string): Promise<boolean> =>
    (await listAgents(client, initial.id)).some(
      (agent) =>
        agent.role === role &&
        agent.status.type !== "created" &&
        !isTerminalAgentStatus(agent.status),
    );

  const applyProject = (next: Project): void => {
    project.set(next);
    actionError.set(null);
  };

  const changeAccess = async (role: string, change: () => Promise<Project>): Promise<void> => {
    try {
      applyProject(await change());
      restartRole.set((await hasStartedAgents(role)) ? role : null);
    } catch (caught) {
      actionError.set(errorMessage(caught));
    }
  };

  const reload = (): Promise<void> =>
    runGuardedLoad({ alive: () => alive, loading, error }, async () => {
      const [projects, settings, nextStatuses, modes] = await Promise.all([
        listProjects(client),
        getProjectSettings(client, initial.id, "roles"),
        getRepoStatus(client, initial.id),
        loadPrModeRepos(client, initial.id),
      ]);
      if (!alive) {
        return;
      }
      const found = projects.find((item) => item.id === initial.id);
      if (found != null) {
        project.set(found);
      }
      roles.set((settings.roles ?? []).map((row) => row.role));
      prMode.set(modes);
      const map: Record<string, RepoStatusDto> = {};
      for (const row of nextStatuses) {
        map[row.repo] = row;
      }
      statuses.set(map);
    });

  const unsub = client.subscribe((event) => {
    if (event.type === "project_saved" && event.project.id === initial.id) {
      project.set(event.project);
      void reload();
    }
  });
  cleanup(() => {
    alive = false;
    unsub();
  });
  void reload();

  return {
    project,
    repos: () => project().repos,
    roles,
    statuses,
    prMode,
    loading,
    error,
    actionError,
    removeId,
    restartRole,
    reload,
    add: async () => {
      const path = await pick("Add repository");
      if (path == null || path === "") {
        return;
      }
      try {
        applyProject(await addRepo(client, initial.id, path));
        await reload();
      } catch (caught) {
        actionError.set(errorMessage(caught));
      }
    },
    askRemove: (repo) => {
      actionError.set(null);
      removeId.set(repo);
    },
    cancelRemove: () => removeId.set(null),
    confirmRemove: async () => {
      const repo = removeId();
      if (repo == null) {
        return;
      }
      try {
        applyProject(await removeRepo(client, initial.id, repo));
        removeId.set(null);
        await reload();
      } catch (caught) {
        actionError.set(errorMessage(caught));
      }
    },
    setAccess: (repo, role, access) =>
      changeAccess(role, () => setRepoAccess(client, initial.id, repo, role, access)),
    resetAccess: (repo, role) =>
      changeAccess(role, () => resetRepoAccess(client, initial.id, repo, role)),
    makePrimary: async (repo) => {
      try {
        applyProject(await setPrimaryRepo(client, initial.id, repo));
      } catch (caught) {
        actionError.set(errorMessage(caught));
      }
    },
    saveChecks: async (repoId, drafts) => {
      try {
        const updated = await setMergeChecks(
          client,
          initial.id,
          repoId,
          checksToDto(drafts),
        );
        applyProject({
          ...project(),
          repos: project().repos.map((item) =>
            item.id === updated.id ? { ...item, ...updated } : item,
          ),
        });
      } catch (caught) {
        actionError.set(errorMessage(caught));
      }
    },
    stop: () => {
      alive = false;
      unsub();
    },
  };
}
