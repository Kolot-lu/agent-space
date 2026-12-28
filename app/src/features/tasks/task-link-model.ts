import type { Task, TaskId, TaskLinkKind } from "../../generated";

/** A linked task and the call that removes the link. */
export type LinkedTask = {
  readonly other: TaskId;
  readonly remove: { readonly task: TaskId; readonly other: TaskId; readonly kind: TaskLinkKind };
};

export type LinkGroup = {
  readonly id: "needs" | "with" | "follow_up_of" | "needed_by" | "follow_ups";
  readonly title: string;
  readonly items: readonly LinkedTask[];
};

function linkedAs(task: Task, kind: TaskLinkKind): TaskId[] {
  return (task.links ?? []).filter((link) => link.kind === kind).map((link) => link.task);
}

/**
 * Every link that touches a task, seen from it: its own and those other tasks hold to it.
 * `needs` is the task's `depends_on`; a `with` link is stored on one side only.
 */
export function linkGroups(task: Task, tasks: readonly Task[]): LinkGroup[] {
  const mine = (kind: TaskLinkKind, others: readonly TaskId[]): LinkedTask[] =>
    others.map((other) => ({ other, remove: { task: task.id, other, kind } }));
  const theirs = (kind: TaskLinkKind, holds: (other: Task) => boolean): LinkedTask[] =>
    tasks
      .filter(holds)
      .map((other) => ({ other: other.id, remove: { task: other.id, other: task.id, kind } }));

  const together = linkedAs(task, "with");
  const fromOthers = tasks
    .filter((other) => !together.includes(other.id) && linkedAs(other, "with").includes(task.id))
    .map((other) => other.id);

  const groups: LinkGroup[] = [
    { id: "needs", title: "Needs", items: mine("needs", task.depends_on) },
    { id: "with", title: "Together with", items: mine("with", [...together, ...fromOthers]) },
    { id: "follow_up_of", title: "Follow-up of", items: mine("follow_up_of", linkedAs(task, "follow_up_of")) },
    { id: "needed_by", title: "Needed by", items: theirs("needs", (other) => other.depends_on.includes(task.id)) },
    {
      id: "follow_ups",
      title: "Follow-ups",
      items: theirs("follow_up_of", (other) => linkedAs(other, "follow_up_of").includes(task.id)),
    },
  ];
  return groups.filter((group) => group.items.length > 0);
}

/** Tasks to link with: by a part of the title or the start of the id. */
export function searchTasks(
  tasks: readonly Task[],
  self: TaskId,
  query: string,
  limit = 6,
): Task[] {
  const wanted = query.trim().toLowerCase();
  if (wanted === "") {
    return [];
  }
  return tasks
    .filter(
      (task) =>
        task.id !== self &&
        (task.title.toLowerCase().includes(wanted) || task.id.toLowerCase().startsWith(wanted)),
    )
    .slice(0, limit);
}
