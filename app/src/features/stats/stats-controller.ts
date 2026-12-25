import { afterReactiveRun } from "../../ui/after-run";
import { signal } from "nsh";
import {
  errorMessage,
  getModelStats,
  listProjects,
  listProviders,
  setRoleModel,
  type DaemonClient,
} from "../../api";
import type {
  ModelHintDto,
  ModelStatsDto,
  Project,
  ProjectId,
  ProviderInfo,
  StatsWindowDto,
} from "../../generated";
import { createDebouncedSave } from "../settings/project-general/identity-save-status";
import {
  ALL_PROJECTS,
  nextStatsSort,
  sortStatsRows,
  type StatsSort,
  type StatsSortKey,
} from "./stats-copy";

const EVENT_RELOAD_MS = 250;

export type StatsController = ReturnType<typeof createStatsController>;

/** Page state: window, project, sort, load and apply-hint. */
export function createStatsController(
  getClient: () => DaemonClient | null,
  getProjects: () => readonly Project[] | null | undefined,
) {
  const window = signal<StatsWindowDto>("last30_days");
  const projectId = signal(ALL_PROJECTS);
  const sort = signal<StatsSort | null>(null);
  const stats = signal<ModelStatsDto | null>(null);
  const providers = signal<ProviderInfo[]>([]);
  const projects = signal<Project[]>([]);
  const loading = signal(false);
  const error = signal<string | null>(null);
  const applying = signal<string | null>(null);
  let generation = 0;
  let unsubscribe: (() => void) | null = null;
  const debounced = createDebouncedSave(() => {
    void reload();
  }, EVENT_RELOAD_MS);

  function attach(): void {
    const client = getClient();
    if (client == null) {
      return;
    }
    unsubscribe?.();
    unsubscribe = client.subscribe((event) => {
      if (shouldReload(event.type)) {
        debounced.schedule();
      }
    });
  }

  function detach(): void {
    unsubscribe?.();
    unsubscribe = null;
    debounced.cancel();
    generation += 1;
  }

  async function reload(): Promise<void> {
    const client = getClient();
    await afterReactiveRun();
    if (client == null) {
      return;
    }
    const token = ++generation;
    loading.set(true);
    try {
      await loadCatalog(client, getProjects, providers, projects);
      const next = await getModelStats(client, queryOf(projectId(), window()));
      if (token === generation) {
        stats.set(next);
        error.set(null);
      }
    } catch (caught) {
      if (token === generation) {
        error.set(errorMessage(caught));
      }
    } finally {
      if (token === generation) {
        loading.set(false);
      }
    }
  }

  function toggleSort(key: StatsSortKey): void {
    sort.set(nextStatsSort(sort(), key));
  }

  async function applyHint(hint: ModelHintDto): Promise<void> {
    await applyRoleHint({
      getClient,
      projectId: projectId(),
      hint,
      applying,
      error,
      reload,
    });
  }

  function visibleRows() {
    const current = stats();
    if (current == null) {
      return [];
    }
    return sortStatsRows(current.rows, sort(), providers());
  }

  function visibleHints(): readonly ModelHintDto[] {
    if (projectId() === ALL_PROJECTS) {
      return [];
    }
    return stats()?.hints ?? [];
  }

  return {
    window,
    projectId,
    sort,
    stats,
    providers,
    projects,
    loading,
    error,
    applying,
    attach,
    detach,
    reload,
    setWindow: (next: StatsWindowDto) => window.set(next),
    setProject: (next: string) => projectId.set(next),
    toggleSort,
    applyHint,
    visibleRows,
    visibleHints,
  };
}

function shouldReload(type: string): boolean {
  return (
    type === "task_saved" || type === "task_deleted" || type === "usage_changed"
  );
}

async function loadCatalog(
  client: DaemonClient,
  getProjects: () => readonly Project[] | null | undefined,
  providers: { set: (value: ProviderInfo[]) => void },
  projects: { set: (value: Project[]) => void },
): Promise<void> {
  const listed = getProjects();
  const [catalog, nextProjects] = await Promise.all([
    listProviders(client),
    listed != null && listed.length > 0
      ? Promise.resolve([...listed])
      : listProjects(client),
  ]);
  providers.set(catalog);
  projects.set(nextProjects);
}

async function applyRoleHint(args: {
  readonly getClient: () => DaemonClient | null;
  readonly projectId: string;
  readonly hint: ModelHintDto;
  readonly applying: { set: (value: string | null) => void };
  readonly error: { set: (value: string | null) => void };
  readonly reload: () => Promise<void>;
}): Promise<void> {
  const client = args.getClient();
  if (client == null || args.projectId === ALL_PROJECTS) {
    return;
  }
  args.applying.set(args.hint.role);
  try {
    await setRoleModel(client, args.projectId as ProjectId, args.hint.role, {
      provider: args.hint.suggested_provider,
      model: args.hint.suggested_model,
    });
    await args.reload();
  } catch (caught) {
    args.error.set(errorMessage(caught));
  } finally {
    args.applying.set(null);
  }
}

function queryOf(
  projectId: string,
  window: StatsWindowDto,
): { project?: ProjectId; window: StatsWindowDto } {
  if (projectId === ALL_PROJECTS) {
    return { window };
  }
  return { project: projectId as ProjectId, window };
}
