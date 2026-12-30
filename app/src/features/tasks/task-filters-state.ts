import { cleanup, computed, effect, linkedSignal } from "nsh";
import { onPlanChanged, type DaemonClient } from "../../api";
import type { Agent, Project, Task, TaskId } from "../../generated";
import { nshStorage, type StoragePort } from "../../shell/notifications/ports";
import {
  FILTER_ALL,
  NO_FILTERS,
  assigneeOptions,
  effectiveFilters,
  nodeOptions,
  phaseOptions,
  roleOptions,
  visibleTaskIds,
  type FilterOptions,
  type TaskFilters,
} from "./task-filters";
import {
  NO_PLAN_LINKS,
  loadTaskPlanLinks,
  type TaskPlanLinks,
} from "./task-filters-data";

export type TaskFilterState = {
  readonly filters: () => TaskFilters;
  readonly options: () => FilterOptions;
  readonly visible: () => ReadonlySet<TaskId> | null;
  readonly setFilter: (key: keyof TaskFilters, value: string) => void;
  /** The filters that narrow the list, each with the words of its chip. */
  readonly chips: () => readonly FilterChip[];
  /** Resets every filter. */
  readonly clear: () => void;
};

export type FilterChip = { readonly key: keyof TaskFilters; readonly label: string };

const STORAGE_PREFIX = "kas.tasks.filters.";

/** Reads a saved selection; anything that is not a filter set is ignored. */
export function parseSavedFilters(raw: string | null): TaskFilters | null {
  if (raw == null) {
    return null;
  }
  try {
    const value = JSON.parse(raw) as Partial<Record<keyof TaskFilters, unknown>>;
    const text = (item: unknown, fallback: string) => (typeof item === "string" ? item : fallback);
    return {
      phase: text(value.phase, FILTER_ALL),
      role: text(value.role, FILTER_ALL),
      node: text(value.node, FILTER_ALL),
      assignee: text(value.assignee, FILTER_ALL),
      query: text(value.query, ""),
    };
  } catch {
    return null;
  }
}

function chipsOf(filters: TaskFilters, options: FilterOptions): FilterChip[] {
  const label = (list: FilterOptions["phases"], value: string) =>
    list.find((option) => option.value === value)?.label ?? value;
  const chips: FilterChip[] = [];
  if (filters.phase !== FILTER_ALL) {
    chips.push({ key: "phase", label: `Phase ${label(options.phases, filters.phase)}` });
  }
  if (filters.role !== FILTER_ALL) {
    chips.push({ key: "role", label: `Role ${filters.role}` });
  }
  if (filters.node !== FILTER_ALL) {
    chips.push({ key: "node", label: `Node ${label(options.nodes, filters.node)}` });
  }
  if (filters.assignee !== FILTER_ALL) {
    chips.push({ key: "assignee", label: `Assignee ${label(options.assignees, filters.assignee)}` });
  }
  if (filters.query.trim() !== "") {
    chips.push({ key: "query", label: `Search "${filters.query.trim()}"` });
  }
  return chips;
}

/**
 * Per-project filter selection plus the plan data behind the option lists.
 * Selection resets when the project changes; plan data reloads on
 * `plan_changed`.
 */
export function bindTaskFilters(props: {
  readonly client: DaemonClient;
  readonly project: () => Project;
  readonly tasks: () => readonly Task[] | null;
  readonly agents?: () => readonly Agent[];
  /** Where the selection is remembered per project. */
  readonly storage?: StoragePort;
}): TaskFilterState {
  const storage = props.storage ?? nshStorage;
  // By id: saving the open project must keep the selection and the plan data.
  const projectId = computed(() => props.project().id);
  // Both follow the project: a new project starts from a clean slate.
  const selected = linkedSignal<TaskFilters>(() => {
    projectId();
    return NO_FILTERS;
  });
  const links = linkedSignal<TaskPlanLinks>(() => {
    projectId();
    return NO_PLAN_LINKS;
  });

  // The user's own change beats a saved selection that arrives late.
  let touched = false;
  effect(() => {
    const project = projectId();
    touched = false;
    let current = true;
    void storage
      .getItem(STORAGE_PREFIX + project)
      .then((raw) => {
        const saved = parseSavedFilters(raw);
        if (current && !touched && saved != null) {
          selected.set(saved);
        }
      })
      .catch(() => undefined);
    cleanup(() => {
      current = false;
    });
  });

  function change(next: TaskFilters): void {
    touched = true;
    selected.set(next);
    void storage.setItem(STORAGE_PREFIX + projectId(), JSON.stringify(next)).catch(() => undefined);
  }

  effect(() => {
    const project = projectId();
    const client = props.client;
    let live = true;
    const load = () =>
      void loadTaskPlanLinks(client, project)
        .then((next) => {
          if (live) {
            links.set(next);
          }
        })
        .catch(() => undefined);
    load();
    const stop = onPlanChanged(client, (changed) => {
      if (changed === project) {
        load();
      }
    });
    cleanup(() => {
      live = false;
      stop();
    });
  });

  const options = (): FilterOptions => ({
    phases: phaseOptions(links().phases),
    roles: roleOptions(props.tasks() ?? []),
    nodes: nodeOptions(links().nodes, links().nodeMap),
    assignees: assigneeOptions(props.tasks() ?? [], props.agents?.() ?? []),
  });
  const filters = () => effectiveFilters(selected(), options());

  return {
    filters,
    options,
    visible: () => visibleTaskIds(props.tasks(), filters(), links().nodeMap),
    setFilter: (key, value) => change({ ...selected(), [key]: value }),
    chips: () => chipsOf(filters(), options()),
    clear: () => change(NO_FILTERS),
  };
}
