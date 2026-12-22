import {
  getPlanNode,
  getPlanOverview,
  type DaemonClient,
} from "../../api";
import type { PlanPhase, ProjectId } from "../../generated";
import type { PlanNodeRef, TaskNodeMap } from "./task-filters";

/** What the filters need from the plan: phases, nodes, and task → node links. */
export type TaskPlanLinks = {
  readonly phases: readonly PlanPhase[];
  readonly nodes: readonly PlanNodeRef[];
  readonly nodeMap: TaskNodeMap;
};

export const NO_PLAN_LINKS: TaskPlanLinks = {
  phases: [],
  nodes: [],
  nodeMap: new Map(),
};

/**
 * Loads the project's phases and which tasks point at which plan node.
 * A node whose detail fails to load is skipped.
 */
export async function loadTaskPlanLinks(
  client: DaemonClient,
  project: ProjectId,
): Promise<TaskPlanLinks> {
  const overview = await getPlanOverview(client, project);
  const details = await Promise.allSettled(
    overview.nodes.map((view) => getPlanNode(client, project, view.node.id)),
  );
  const nodeMap = new Map<string, string[]>();
  const nodes: PlanNodeRef[] = [];
  for (const settled of details) {
    if (settled.status !== "fulfilled" || settled.value.tasks.length === 0) {
      continue;
    }
    const { node } = settled.value.view;
    nodes.push({ id: node.id, title: node.title });
    for (const task of settled.value.tasks) {
      nodeMap.set(task.id, [...(nodeMap.get(task.id) ?? []), node.id]);
    }
  }
  return {
    phases: overview.phases.map((view) => view.phase),
    nodes,
    nodeMap,
  };
}
