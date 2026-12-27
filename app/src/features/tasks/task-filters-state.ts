import { cleanup, computed, effect, linkedSignal } from "nsh";
import { onPlanChanged, type DaemonClient } from "../../api";
import type { Project, Task, TaskId } from "../../generated";
import {
  NO_FILTERS,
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
};

/**
 * Per-project filter selection plus the plan data behind the option lists.
 * Selection resets when the project changes; plan data reloads on
 * `plan_changed`.
 */
export function bindTaskFilters(props: {
  readonly client: DaemonClient;
  readonly project: () => Project;
  readonly tasks: () => readonly Task[] | null;
}): TaskFilterState {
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
  });
  const filters = () => effectiveFilters(selected(), options());

  return {
    filters,
    options,
    visible: () => visibleTaskIds(props.tasks(), filters(), links().nodeMap),
    setFilter: (key, value) => selected.update((current) => ({ ...current, [key]: value })),
  };
}
