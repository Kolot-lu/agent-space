import type { NodeDetail, PlanNode, PlanOverview, TaskBrief } from "../src/generated";
import {
  NODE_TASKS,
  PLAN_IDS,
  SAMPLE_TASKS,
} from "./plan-sample";

export function sampleNodeDetail(
  overview: PlanOverview,
  nodeId: string,
): NodeDetail | null {
  const view = overview.nodes.find((item) => item.node.id === nodeId);
  if (view == null) {
    return null;
  }
  const breadcrumb = [];
  let cursor: PlanNode | undefined = view.node;
  const byId = new Map(overview.nodes.map((item) => [item.node.id, item.node]));
  const chain: PlanNode[] = [];
  while (cursor != null) {
    chain.unshift(cursor);
    cursor = cursor.parent != null ? byId.get(cursor.parent) : undefined;
  }
  for (const item of chain) {
    breadcrumb.push({ id: item.id, title: item.title });
  }
  const taskIds = NODE_TASKS[nodeId] ?? [];
  const tasks: TaskBrief[] = SAMPLE_TASKS.filter((item) =>
    taskIds.includes(item.id),
  ).map((item) => ({
    id: item.id,
    title: item.title,
    role: item.role,
    status: item.status,
  }));
  return {
    view,
    breadcrumb,
    children: overview.nodes.filter((item) => item.node.parent === nodeId),
    tasks,
    edges: overview.edges.filter(
      (edge) => edge.from === nodeId || edge.to === nodeId,
    ),
    decisions:
      nodeId === PLAN_IDS.ordersApi
        ? [{ id: "40000000-0000-4000-8000-000000000001", title: "D-7 Money as integer cents" }]
        : [],
  };
}
