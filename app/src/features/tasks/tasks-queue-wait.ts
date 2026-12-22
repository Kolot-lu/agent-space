import type {
  Agent,
  MergeEntryDto,
  ProjectRepo,
  Task,
} from "../../generated";
import { repoHasChecks, visibleQueue } from "./tasks-queue-text";

/** Review tasks that have not joined this repository's merge queue yet. */
export function waitingReviewTasks(
  repo: ProjectRepo,
  repos: readonly ProjectRepo[],
  tasks: readonly Task[] | null,
  agents: readonly Agent[],
  entries: readonly MergeEntryDto[],
): Task[] {
  if (!repoHasChecks(repo) || tasks == null) {
    return [];
  }
  const queued = new Set(
    visibleQueue(entries)
      .filter((entry) => entry.repo === repo.id)
      .map((entry) => entry.task),
  );
  return tasks.filter(
    (task) =>
      task.status.type === "review" &&
      !queued.has(task.id) &&
      taskRepoIds(task, agents, repos).includes(repo.id),
  );
}

/** Repository ids a task would merge into, from checkout, role, or primary. */
export function taskRepoIds(
  task: Task,
  agents: readonly Agent[],
  repos: readonly ProjectRepo[],
): string[] {
  const fromAgent = checkoutRepos(task, agents);
  if (fromAgent.length > 0) {
    return fromAgent.filter((id) => repos.some((repo) => repo.id === id));
  }
  const byRole = repos.filter((repo) => repo.roles?.includes(task.role) === true);
  if (byRole.length > 0) {
    return byRole.map((repo) => repo.id);
  }
  const primary = repos.find((repo) => repo.primary === true) ?? repos[0];
  return primary != null ? [primary.id] : [];
}

function checkoutRepos(task: Task, agents: readonly Agent[]): string[] {
  if (task.assignee == null) {
    return [];
  }
  const agent = agents.find((item) => item.id === task.assignee);
  const workspace = agent?.workspace;
  if (workspace == null || workspace.kind !== "worktree") {
    return [];
  }
  return [workspace.repo, ...workspace.others.map((checkout) => checkout.repo)];
}
