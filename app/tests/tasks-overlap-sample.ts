import type { Overlap, Task, TaskStatus } from "../src/generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";

const PROJECT = SAMPLE_WORKSPACE_PROJECT.id;
const BACKEND = SAMPLE_AGENTS.find((a) => a.name === "backend")!;
const FRONTEND = SAMPLE_AGENTS.find((a) => a.name === "frontend")!;

export const OVERLAP_ORDERS = "11111111-1111-4111-8111-111111111201";
export const OVERLAP_CHECKOUT = "11111111-1111-4111-8111-111111111202";
export const OVERLAP_TODO = "11111111-1111-4111-8111-111111111203";
export const OVERLAP_DONE = "11111111-1111-4111-8111-111111111204";
export const OVERLAP_PAY = "11111111-1111-4111-8111-111111111205";

function task(
  id: string,
  title: string,
  status: TaskStatus,
  role: string,
  assignee: string,
  summary?: string,
): Task {
  return {
    id,
    project_id: PROJECT,
    title,
    spec: {
      description: title,
      steps: [],
      files: [],
      acceptance: [],
    },
    role,
    status,
    assignee,
    depends_on: [],
    active_ms: 0,
    summary,
  };
}

export const PAIR_TASKS: Task[] = [
  task(OVERLAP_TODO, "Invoice PDF", { type: "todo" }, "backend", BACKEND.id),
  task(
    OVERLAP_ORDERS,
    "Orders API",
    { type: "in_progress" },
    "backend",
    BACKEND.id,
    "Handlers in crates/orders",
  ),
  task(
    OVERLAP_CHECKOUT,
    "Checkout UI",
    { type: "review" },
    "frontend",
    FRONTEND.id,
  ),
  task(OVERLAP_DONE, "Cart page", { type: "done" }, "frontend", FRONTEND.id),
];

export const TWO_PARTNER_TASKS: Task[] = [
  ...PAIR_TASKS,
  task(
    OVERLAP_PAY,
    "Payments webhook",
    { type: "in_progress" },
    "backend",
    BACKEND.id,
  ),
];

export const PAIR_OVERLAPS: Overlap[] = [
  {
    task_a: OVERLAP_ORDERS,
    task_b: OVERLAP_CHECKOUT,
    paths: ["crates/orders/**", "crates/orders/src/lib.rs"],
  },
];

export const TWO_PARTNER_OVERLAPS: Overlap[] = [
  {
    task_a: OVERLAP_ORDERS,
    task_b: OVERLAP_CHECKOUT,
    paths: ["crates/orders/**"],
  },
  {
    task_a: OVERLAP_ORDERS,
    task_b: OVERLAP_PAY,
    paths: ["crates/orders/**", "crates/pay/**"],
  },
];
