import type { Agent, PlanPhase, Task, TaskId } from "../../generated";
import type { SelectFieldOption } from "../../ui";

/** Select value meaning "no filter". */
export const FILTER_ALL = "all";

export type TaskFilters = {
  readonly phase: string;
  readonly role: string;
  readonly node: string;
  /** An agent id, `UNASSIGNED`, or "all". */
  readonly assignee: string;
  /** Text that must be in the title or the id; empty is no search. */
  readonly query: string;
};

/** Select value of the tasks nobody works on. */
export const UNASSIGNED = "unassigned";

export const NO_FILTERS: TaskFilters = {
  phase: FILTER_ALL,
  role: FILTER_ALL,
  node: FILTER_ALL,
  assignee: FILTER_ALL,
  query: "",
};

/** Task id → ids of the plan nodes the task points at. */
export type TaskNodeMap = ReadonlyMap<string, readonly string[]>;

export type PlanNodeRef = {
  readonly id: string;
  readonly title: string;
};

export type FilterOptions = {
  readonly phases: readonly SelectFieldOption[];
  readonly roles: readonly SelectFieldOption[];
  readonly nodes: readonly SelectFieldOption[];
  readonly assignees: readonly SelectFieldOption[];
};

/** True when at least one filter narrows the list. */
export function isFiltering(filters: TaskFilters): boolean {
  return (
    filters.phase !== FILTER_ALL ||
    filters.role !== FILTER_ALL ||
    filters.node !== FILTER_ALL ||
    filters.assignee !== FILTER_ALL ||
    filters.query.trim() !== ""
  );
}

/** Tasks that pass every active filter. "All" is no filter. */
export function filterTasks(
  tasks: readonly Task[],
  filters: TaskFilters,
  nodeMap: TaskNodeMap,
): Task[] {
  const query = filters.query.trim().toLowerCase();
  return tasks.filter(
    (task) =>
      (query === "" ||
        task.title.toLowerCase().includes(query) ||
        task.id.toLowerCase().includes(query)) &&
      (filters.assignee === FILTER_ALL ||
        (filters.assignee === UNASSIGNED
          ? task.assignee == null
          : task.assignee === filters.assignee)) &&
      (filters.phase === FILTER_ALL || task.phase_id === filters.phase) &&
      (filters.role === FILTER_ALL || task.role === filters.role) &&
      (filters.node === FILTER_ALL ||
        (nodeMap.get(task.id) ?? []).includes(filters.node)),
  );
}

/** Ids of the tasks that pass, or null when nothing is filtered. */
export function visibleTaskIds(
  tasks: readonly Task[] | null,
  filters: TaskFilters,
  nodeMap: TaskNodeMap,
): ReadonlySet<TaskId> | null {
  if (tasks == null || !isFiltering(filters)) {
    return null;
  }
  return new Set(filterTasks(tasks, filters, nodeMap).map((task) => task.id));
}

/** Keeps only the tasks in `visible`; null keeps everything. */
export function onlyVisible(
  tasks: readonly Task[] | null,
  visible: ReadonlySet<TaskId> | null,
): readonly Task[] | null {
  if (tasks == null || visible == null) {
    return tasks;
  }
  return tasks.filter((task) => visible.has(task.id));
}

/** "All phases" first, then phases in plan order labelled "n · Name". */
export function phaseOptions(
  phases: readonly PlanPhase[],
): SelectFieldOption[] {
  const ordered = [...phases].sort((a, b) => a.number - b.number);
  return [
    { value: FILTER_ALL, label: "All phases" },
    ...ordered.map((phase) => ({
      value: phase.id,
      label: `${phase.number} · ${phase.name}`,
    })),
  ];
}

/** "All roles" first, then the roles that occur in the tasks, sorted. */
export function roleOptions(tasks: readonly Task[]): SelectFieldOption[] {
  const roles = [...new Set(tasks.map((task) => task.role))]
    .filter((role) => role !== "")
    .sort((a, b) => a.localeCompare(b));
  return [
    { value: FILTER_ALL, label: "All roles" },
    ...roles.map((role) => ({ value: role, label: role })),
  ];
}

/** "All nodes" first, then plan nodes that have tasks, sorted by title. */
export function nodeOptions(
  nodes: readonly PlanNodeRef[],
  nodeMap: TaskNodeMap,
): SelectFieldOption[] {
  const used = new Set<string>();
  for (const ids of nodeMap.values()) {
    for (const id of ids) {
      used.add(id);
    }
  }
  const withTasks = nodes
    .filter((node) => used.has(node.id))
    .sort((a, b) => a.title.localeCompare(b.title));
  return [
    { value: FILTER_ALL, label: "All nodes" },
    ...withTasks.map((node) => ({ value: node.id, label: node.title })),
  ];
}

/** "All assignees", "Unassigned", then the agents that have tasks, by name. */
export function assigneeOptions(
  tasks: readonly Task[],
  agents: readonly Agent[],
): SelectFieldOption[] {
  const used = new Set(tasks.map((task) => task.assignee).filter((id) => id != null));
  const named = agents
    .filter((agent) => used.has(agent.id))
    .sort((a, b) => a.name.localeCompare(b.name));
  return [
    { value: FILTER_ALL, label: "All assignees" },
    { value: UNASSIGNED, label: "Unassigned" },
    ...named.map((agent) => ({ value: agent.id as string, label: agent.name })),
  ];
}

/** Falls back to "All" for a selection its option list no longer offers. */
export function effectiveFilters(
  filters: TaskFilters,
  options: FilterOptions,
): TaskFilters {
  const keep = (value: string, list: readonly SelectFieldOption[]) =>
    list.some((option) => option.value === value) ? value : FILTER_ALL;
  return {
    phase: keep(filters.phase, options.phases),
    role: keep(filters.role, options.roles),
    node: keep(filters.node, options.nodes),
    assignee: keep(filters.assignee, options.assignees),
    query: filters.query,
  };
}
