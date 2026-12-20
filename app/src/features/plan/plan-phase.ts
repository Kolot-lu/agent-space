import {
  getPlanNode,
  getPlanPhase,
  type DaemonClient,
} from "../../api";
import type { NodeView, PlanNodeId, ProjectId } from "../../generated";
import { descendantIds } from "./plan-tree";

/**
 * Node ids that have no task in `phaseId`, including descendants.
 * A parent stays undimmed when any descendant belongs to the phase.
 */
export async function dimmedIdsForPhase(options: {
  readonly client: DaemonClient;
  readonly projectId: ProjectId;
  readonly phaseId: string;
  readonly views: readonly NodeView[];
  readonly visibleIds: readonly PlanNodeId[];
}): Promise<Set<string>> {
  const phase = await getPlanPhase(
    options.client,
    options.projectId,
    options.phaseId,
  );
  const taskIds = new Set(phase.tasks.map((task) => task.id));
  const inPhase = new Set<string>();
  for (const view of options.views) {
    const detail = await getPlanNode(
      options.client,
      options.projectId,
      view.node.id,
    );
    if (!detail.tasks.some((task) => taskIds.has(task.id))) {
      continue;
    }
    for (const crumb of detail.breadcrumb) {
      inPhase.add(crumb.id);
    }
    inPhase.add(view.node.id);
  }
  const dimmed = new Set<string>();
  for (const id of options.visibleIds) {
    const tree = descendantIds(options.views, id);
    let hit = false;
    for (const item of tree) {
      if (inPhase.has(item)) {
        hit = true;
        break;
      }
    }
    if (!hit) {
      dimmed.add(id);
    }
  }
  return dimmed;
}
