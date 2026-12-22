import type {
  NodeDetail,
  NodeView,
  PhaseView,
  PlanNode,
  PlanOverview,
  PlanPhase,
  Progress,
  Task,
  TaskBrief,
} from "../src/generated";
import {
  INITIAL_REVIEW_TASKS,
  REVIEW_PROJECT,
  REVIEW_TASK_CLEAN,
  REVIEW_TASK_CONFLICTS,
  REVIEW_TASK_INPLACE,
  REVIEW_TASK_TODO,
} from "./tasks-review-sample";

export const FILTER_PHASE_ONE = "50000000-0000-4000-8000-000000000001";
export const FILTER_PHASE_TWO = "50000000-0000-4000-8000-000000000002";
export const FILTER_NODE_ORDERS = "60000000-0000-4000-8000-000000000001";
export const FILTER_NODE_PAYMENTS = "60000000-0000-4000-8000-000000000002";
export const FILTER_NODE_EMPTY = "60000000-0000-4000-8000-000000000003";

type Placement = {
  readonly role: string;
  readonly phase: string;
  readonly node: string;
};

const PLACEMENTS: Readonly<Record<string, Placement>> = {
  [REVIEW_TASK_CLEAN]: { role: "backend", phase: FILTER_PHASE_ONE, node: FILTER_NODE_ORDERS },
  [REVIEW_TASK_CONFLICTS]: { role: "tests", phase: FILTER_PHASE_ONE, node: FILTER_NODE_PAYMENTS },
  [REVIEW_TASK_TODO]: { role: "frontend", phase: FILTER_PHASE_TWO, node: FILTER_NODE_ORDERS },
  [REVIEW_TASK_INPLACE]: { role: "backend", phase: FILTER_PHASE_TWO, node: FILTER_NODE_PAYMENTS },
};

/** Review tasks spread over two phases, three roles and two plan nodes. */
export function filterTasks(): Task[] {
  return INITIAL_REVIEW_TASKS.map((task) => {
    const placed = PLACEMENTS[task.id];
    return placed == null
      ? task
      : { ...task, role: placed.role, phase_id: placed.phase };
  });
}

const PROGRESS: Progress = {
  status: "in_progress",
  percent: 50,
  tasks_total: 2,
  tasks_done: 1,
  hours_total: 8,
  hours_done: 4,
};

function phase(id: string, number: number, name: string): PlanPhase {
  return {
    id,
    project_id: REVIEW_PROJECT,
    number,
    name,
    goal: "",
    exit_criteria: [],
    created_at: 1,
  };
}

function node(id: string, title: string): PlanNode {
  return {
    id,
    project_id: REVIEW_PROJECT,
    kind: "module",
    title,
    description: "",
    stack: [],
    paths: [],
    decisions: [],
    order: 0,
    reconciliation_accepted: false,
    created_at: 1,
    updated_at: 1,
  };
}

const NODES = [
  node(FILTER_NODE_PAYMENTS, "Payments"),
  node(FILTER_NODE_ORDERS, "Orders API"),
  node(FILTER_NODE_EMPTY, "Invoices"),
];

export function filterPlanOverview(): PlanOverview {
  const phases: PhaseView[] = [
    { phase: phase(FILTER_PHASE_TWO, 2, "Orders & payments"), progress: PROGRESS },
    { phase: phase(FILTER_PHASE_ONE, 1, "Foundations"), progress: PROGRESS },
  ];
  const nodes: NodeView[] = NODES.map((stored) => ({
    node: stored,
    progress: PROGRESS,
    roles: [],
  }));
  return { nodes, edges: [], phases, product: PROGRESS };
}

/** Detail of one plan node: the tasks that point at it. */
export function filterNodeDetail(nodeId: string): NodeDetail | null {
  const view = filterPlanOverview().nodes.find((item) => item.node.id === nodeId);
  if (view == null) {
    return null;
  }
  const tasks: TaskBrief[] = filterTasks()
    .filter((task) => PLACEMENTS[task.id]?.node === nodeId)
    .map((task) => ({ id: task.id, title: task.title, role: task.role, status: task.status }));
  return {
    view,
    breadcrumb: [],
    children: [],
    tasks,
    edges: [],
    decisions: [],
  };
}
