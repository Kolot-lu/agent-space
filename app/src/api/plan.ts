import type {
  Estimate,
  NodeBox,
  NodeDetail,
  NodeStatus,
  NodeView,
  PhaseDetail,
  PhaseId,
  PlanDeleted,
  PlanEdge,
  PlanLayout,
  PlanNode,
  PlanNodeId,
  PlanNodeInput,
  PlanNodeKind,
  PlanOverview,
  PlanPhase,
  PlanPhaseInput,
  ProgressReport,
  ProjectId,
  Task,
  TaskId,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type {
  Estimate,
  NodeDetail,
  PhaseDetail,
  PlanDeleted,
  PlanEdge,
  PlanLayout,
  PlanNode,
  PlanNodeId,
  PlanNodeInput,
  PlanOverview,
  PlanPhase,
  PlanPhaseInput,
  ProgressReport,
};

/** One laid-out plan node the canvas draws. Positions come from the daemon. */
export type PlanMapNode = {
  readonly id: PlanNodeId;
  readonly parent: PlanNodeId | null;
  readonly title: string;
  readonly kind: PlanNodeKind;
  readonly status: NodeStatus;
  readonly percent: number;
  readonly role: string;
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
};

/**
 * Joins overview nodes with layout boxes. Drops a view that has no box
 * (collapsed subtree). Never recomputes coordinates.
 */
export function mapPlanNodes(
  views: readonly NodeView[],
  boxes: readonly NodeBox[],
): PlanMapNode[] {
  const byId = new Map(views.map((view) => [view.node.id, view]));
  const mapped: PlanMapNode[] = [];
  for (const box of boxes) {
    const view = byId.get(box.id);
    if (view == null) {
      continue;
    }
    mapped.push({
      id: view.node.id,
      parent: view.node.parent ?? null,
      title: view.node.title,
      kind: view.node.kind,
      status: view.progress.status,
      percent: view.progress.percent,
      role: view.roles[0] ?? "",
      x: box.x,
      y: box.y,
      w: box.w,
      h: box.h,
    });
  }
  return mapped;
}

/**
 * Feature nodes that have children start collapsed (S5: open on the root).
 */
export function defaultCollapsedIds(
  views: readonly NodeView[],
): PlanNodeId[] {
  const parents = new Set<PlanNodeId>();
  for (const view of views) {
    if (view.node.parent != null) {
      parents.add(view.node.parent);
    }
  }
  return views
    .filter((view) => view.node.kind === "feature" && parents.has(view.node.id))
    .map((view) => view.node.id);
}

/**
 * Depth-limited plan tree (`get_plan_overview`).
 */
export async function getPlanOverview(
  client: DaemonClient,
  projectId: ProjectId,
  depth?: number,
): Promise<PlanOverview> {
  const outcome = await client.request({
    type: "get_plan_overview",
    project_id: projectId,
    ...(depth != null ? { depth } : {}),
  });
  return expectOutput(outcome, "plan_overview", "get_plan_overview").overview;
}

/** One plan node with breadcrumb, children and tasks (`get_plan_node`). */
export async function getPlanNode(
  client: DaemonClient,
  projectId: ProjectId,
  nodeId: PlanNodeId,
): Promise<NodeDetail> {
  const outcome = await client.request({
    type: "get_plan_node",
    project_id: projectId,
    node_id: nodeId,
  });
  return expectOutput(outcome, "plan_node_detail", "get_plan_node").detail;
}

/** One phase with its tasks (`get_plan_phase`). */
export async function getPlanPhase(
  client: DaemonClient,
  projectId: ProjectId,
  phaseId: PhaseId,
): Promise<PhaseDetail> {
  const outcome = await client.request({
    type: "get_plan_phase",
    project_id: projectId,
    phase_id: phaseId,
  });
  return expectOutput(outcome, "plan_phase_detail", "get_plan_phase").detail;
}

/** Product and per-phase progress (`get_plan_progress`). */
export async function getPlanProgress(
  client: DaemonClient,
  projectId: ProjectId,
): Promise<ProgressReport> {
  const outcome = await client.request({
    type: "get_plan_progress",
    project_id: projectId,
  });
  return expectOutput(outcome, "plan_progress", "get_plan_progress").report;
}

/** Canvas boxes for visible plan nodes (`get_plan_layout`). */
export async function getPlanLayout(
  client: DaemonClient,
  projectId: ProjectId,
  collapsed: readonly PlanNodeId[],
): Promise<PlanLayout> {
  const outcome = await client.request({
    type: "get_plan_layout",
    project_id: projectId,
    collapsed: [...collapsed],
  });
  return expectOutput(outcome, "plan_layout", "get_plan_layout").layout;
}

/** Creates or updates a plan node (`upsert_plan_node`). */
export async function upsertPlanNode(
  client: DaemonClient,
  params: {
    readonly projectId: ProjectId;
    readonly nodeId?: PlanNodeId;
    readonly input: PlanNodeInput;
  },
): Promise<PlanNode> {
  const outcome = await client.request({
    type: "upsert_plan_node",
    project_id: params.projectId,
    ...(params.nodeId != null ? { node_id: params.nodeId } : {}),
    input: params.input,
  });
  return expectOutput(outcome, "plan_node", "upsert_plan_node").node;
}

/** Deletes a plan node (`delete_plan_node`). */
export async function deletePlanNode(
  client: DaemonClient,
  projectId: ProjectId,
  nodeId: PlanNodeId,
  cascade: boolean,
): Promise<PlanDeleted> {
  const outcome = await client.request({
    type: "delete_plan_node",
    project_id: projectId,
    node_id: nodeId,
    cascade,
  });
  return expectOutput(outcome, "plan_deleted", "delete_plan_node").deleted;
}

/** Stores a plan edge (`link_plan_nodes`). */
export async function linkPlanNodes(
  client: DaemonClient,
  projectId: ProjectId,
  edge: PlanEdge,
): Promise<void> {
  const outcome = await client.request({
    type: "link_plan_nodes",
    project_id: projectId,
    edge,
  });
  expectOutput(outcome, "done", "link_plan_nodes");
}

/** Removes a plan edge (`unlink_plan_nodes`). */
export async function unlinkPlanNodes(
  client: DaemonClient,
  projectId: ProjectId,
  edge: PlanEdge,
): Promise<void> {
  const outcome = await client.request({
    type: "unlink_plan_nodes",
    project_id: projectId,
    edge,
  });
  expectOutput(outcome, "done", "unlink_plan_nodes");
}

/** Creates or updates a phase (`upsert_plan_phase`). */
export async function upsertPlanPhase(
  client: DaemonClient,
  params: {
    readonly projectId: ProjectId;
    readonly phaseId?: PhaseId;
    readonly input: PlanPhaseInput;
  },
): Promise<PlanPhase> {
  const outcome = await client.request({
    type: "upsert_plan_phase",
    project_id: params.projectId,
    ...(params.phaseId != null ? { phase_id: params.phaseId } : {}),
    input: params.input,
  });
  return expectOutput(outcome, "plan_phase", "upsert_plan_phase").phase;
}

/** Deletes a phase (`delete_plan_phase`). */
export async function deletePlanPhase(
  client: DaemonClient,
  params: {
    readonly projectId: ProjectId;
    readonly phaseId: PhaseId;
    readonly reassignTo?: PhaseId;
  },
): Promise<void> {
  const outcome = await client.request({
    type: "delete_plan_phase",
    project_id: params.projectId,
    phase_id: params.phaseId,
    ...(params.reassignTo != null ? { reassign_to: params.reassignTo } : {}),
  });
  expectOutput(outcome, "done", "delete_plan_phase");
}

/** Replaces a task's phase, nodes and estimate (`set_task_plan`). */
export async function setTaskPlan(
  client: DaemonClient,
  params: {
    readonly projectId: ProjectId;
    readonly taskId: TaskId;
    readonly phaseId?: PhaseId;
    readonly nodeIds: readonly PlanNodeId[];
    readonly estimate?: Estimate;
  },
): Promise<Task> {
  const outcome = await client.request({
    type: "set_task_plan",
    project_id: params.projectId,
    task_id: params.taskId,
    ...(params.phaseId != null ? { phase_id: params.phaseId } : {}),
    node_ids: [...params.nodeIds],
    ...(params.estimate != null ? { estimate: params.estimate } : {}),
  });
  return expectOutput(outcome, "task", "set_task_plan").task;
}

export type PlanChangedHandler = (project: ProjectId) => void;

/**
 * Subscribes to `plan_changed`. Returns an unsubscribe function.
 */
export function onPlanChanged(
  client: DaemonClient,
  handler: PlanChangedHandler,
): () => void {
  if (client.subscribe == null) {
    return () => undefined;
  }
  return client.subscribe((event) => {
    if (event.type !== "plan_changed") {
      return;
    }
    handler(event.project);
  });
}
