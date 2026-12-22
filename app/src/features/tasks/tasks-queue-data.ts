import type { Signal } from "nsh";
import {
  cancelMerge,
  getMergeQueue,
  listProjects,
  retryMerge,
  type DaemonClient,
} from "../../api";
import type {
  MergeEntryDto,
  Project,
  ProjectRepo,
  TaskId,
} from "../../generated";

/** Inserts or replaces one entry in the loaded queue snapshot. */
export function upsertQueueEntry(
  list: readonly MergeEntryDto[],
  entry: MergeEntryDto,
): MergeEntryDto[] {
  const index = list.findIndex((item) => item.id === entry.id);
  if (index < 0) {
    return [...list, entry];
  }
  return list.map((item) => (item.id === entry.id ? entry : item));
}

/** Reloads the project queue and the latest repository list. */
export async function reloadTasksQueue(
  client: DaemonClient,
  project: Project,
  entries: Signal<MergeEntryDto[]>,
  repos: Signal<ProjectRepo[]>,
  error: Signal<string | null>,
): Promise<void> {
  try {
    entries.set(await getMergeQueue(client, project.id));
    repos.set(await loadQueueRepos(client, project));
    error.set(null);
  } catch (caught) {
    error.set(caught instanceof Error ? caught.message : String(caught));
  }
}

/** Retries one blocked queue entry. */
export async function retryQueueEntry(
  client: DaemonClient,
  entry: MergeEntryDto["id"],
  busy: Signal<boolean>,
  error: Signal<string | null>,
  entries: Signal<MergeEntryDto[]>,
): Promise<void> {
  busy.set(true);
  try {
    const updated = await retryMerge(client, entry);
    entries.update((list) => upsertQueueEntry(list, updated));
    error.set(null);
  } catch (caught) {
    error.set(caught instanceof Error ? caught.message : String(caught));
  } finally {
    busy.set(false);
  }
}

/** Cancels every queue entry of one task, then reloads. */
export async function cancelQueueTask(
  client: DaemonClient,
  task: TaskId,
  project: Project,
  busy: Signal<boolean>,
  error: Signal<string | null>,
  entries: Signal<MergeEntryDto[]>,
  repos: Signal<ProjectRepo[]>,
): Promise<void> {
  busy.set(true);
  try {
    await cancelMerge(client, task);
    await reloadTasksQueue(client, project, entries, repos, error);
  } catch (caught) {
    error.set(caught instanceof Error ? caught.message : String(caught));
  } finally {
    busy.set(false);
  }
}

async function loadQueueRepos(
  client: DaemonClient,
  project: Project,
): Promise<ProjectRepo[]> {
  try {
    const projects = await listProjects(client);
    const found = projects.find((item) => item.id === project.id);
    return found?.repos ?? project.repos;
  } catch {
    return project.repos;
  }
}
