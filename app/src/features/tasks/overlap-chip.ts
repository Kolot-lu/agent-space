import type { Overlap, Task, TaskId, TaskStatus } from "../../generated";

export type OverlapChipCopy = {
  readonly text: string;
  readonly accessibilityLabel: string;
};

const SHORT_ID_LEN = 8;

/**
 * Chip is shown only while the task is In progress or Review.
 */
export function showsOverlapChip(status: TaskStatus): boolean {
  return status.type === "in_progress" || status.type === "review";
}

/**
 * Warning-chip copy for one task, or `null` when it is not in a pair.
 */
export function overlapChipCopy(
  taskId: TaskId,
  overlaps: readonly Overlap[],
  titles: ReadonlyMap<string, string>,
): OverlapChipCopy | null {
  const involved = overlaps.filter(
    (pair) => pair.task_a === taskId || pair.task_b === taskId,
  );
  if (involved.length === 0) {
    return null;
  }
  const paths = uniqueSorted(involved.flatMap((pair) => pair.paths));
  if (paths.length === 0) {
    return null;
  }
  const partners = partnerLabels(taskId, involved, titles);
  if (partners.length === 0) {
    return null;
  }
  const extra = paths.length > 1 ? ` (+${paths.length - 1})` : "";
  const who = partnerPhrase(partners);
  return {
    text: `touches ${paths[0]}${extra} also edited ${who}`,
    accessibilityLabel: `touches ${paths.join(", ")} also edited ${who}`,
  };
}

/**
 * Title lookup for the chip helper, keyed by task id.
 */
export function taskTitles(
  tasks: readonly Task[],
): ReadonlyMap<string, string> {
  const titles = new Map<string, string>();
  for (const task of tasks) {
    titles.set(task.id, task.title);
  }
  return titles;
}

function partnerLabels(
  taskId: TaskId,
  involved: readonly Overlap[],
  titles: ReadonlyMap<string, string>,
): string[] {
  const ids = new Set<string>();
  for (const pair of involved) {
    ids.add(pair.task_a === taskId ? pair.task_b : pair.task_a);
  }
  return [...ids]
    .map((id) => titles.get(id) ?? shortTaskId(id))
    .sort((left, right) => left.localeCompare(right));
}

function partnerPhrase(partners: readonly string[]): string {
  const first = partners[0];
  if (first == null) {
    return "";
  }
  if (partners.length === 1) {
    return `by “${first}”`;
  }
  return `by “${first}” and ${partners.length - 1} more`;
}

function uniqueSorted(paths: readonly string[]): string[] {
  return [...new Set(paths)].sort((left, right) => left.localeCompare(right));
}

function shortTaskId(id: string): string {
  return id.length <= SHORT_ID_LEN ? id : id.slice(0, SHORT_ID_LEN);
}
