import type { Project, ProjectId } from "../../generated";

/** Projects the sidebar lists at most; the rest are one press away on the Projects page. */
export const SIDEBAR_PROJECT_LIMIT = 3;

/**
 * Sidebar projects: the open one first, then the most recently opened, then the newest.
 * `recent` is most recent first; unknown ids are ignored.
 */
export function sidebarProjects(
  projects: readonly Project[],
  current: ProjectId | null,
  recent: readonly ProjectId[],
  limit: number = SIDEBAR_PROJECT_LIMIT,
): Project[] {
  const rank = new Map<ProjectId, number>();
  recent.forEach((id, index) => {
    if (!rank.has(id)) {
      rank.set(id, index);
    }
  });
  const score = (project: Project): number => {
    if (project.id === current) {
      return -1;
    }
    return rank.get(project.id) ?? Number.MAX_SAFE_INTEGER;
  };
  return [...projects]
    .sort((a, b) => score(a) - score(b) || b.created_at - a.created_at)
    .slice(0, Math.max(0, limit));
}
