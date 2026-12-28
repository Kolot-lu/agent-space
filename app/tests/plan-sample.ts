import type {
  Forecast,
  NodeView,
  PhaseView,
  PlanEdge,
  PlanNode,
  PlanOverview,
  PlanPhase,
  Progress,
  Task,
  TaskStatus,
} from "../src/generated";
import { SAMPLE_PROJECT_ID } from "../src/api/sample-project";

export const PLAN_NOW_MS = Date.parse("2026-12-20T12:00:00Z");

export const PLAN_IDS = {
  root: "10000000-0000-4000-8000-000000000001",
  catalog: "10000000-0000-4000-8000-000000000002",
  orders: "10000000-0000-4000-8000-000000000003",
  accounts: "10000000-0000-4000-8000-000000000004",
  admin: "10000000-0000-4000-8000-000000000005",
  listing: "10000000-0000-4000-8000-000000000006",
  search: "10000000-0000-4000-8000-000000000007",
  ordersApi: "10000000-0000-4000-8000-000000000008",
  payments: "10000000-0000-4000-8000-000000000009",
  invoices: "10000000-0000-4000-8000-00000000000a",
  orderModel: "10000000-0000-4000-8000-00000000000b",
  rest: "10000000-0000-4000-8000-00000000000c",
  checkout: "10000000-0000-4000-8000-00000000000d",
  auth: "10000000-0000-4000-8000-00000000000e",
  profiles: "10000000-0000-4000-8000-00000000000f",
  dashboard: "10000000-0000-4000-8000-000000000010",
  ordersTable: "10000000-0000-4000-8000-000000000011",
  nestedFeature: "10000000-0000-4000-8000-000000000012",
  nestedChild: "10000000-0000-4000-8000-000000000013",
} as const;

export const PHASE_IDS = {
  foundations: "20000000-0000-4000-8000-000000000001",
  orders: "20000000-0000-4000-8000-000000000002",
  admin: "20000000-0000-4000-8000-000000000003",
  handover: "20000000-0000-4000-8000-000000000004",
} as const;

export const TASK_IDS = {
  schema: "30000000-0000-4000-8000-000000000001",
  ordersApi: "30000000-0000-4000-8000-000000000002",
  checkout: "30000000-0000-4000-8000-000000000003",
  admin: "30000000-0000-4000-8000-000000000004",
} as const;

function progress(
  status: Progress["status"],
  percent: number,
): Progress {
  return {
    status,
    percent,
    tasks_total: percent === 0 ? 0 : 1,
    tasks_done: status === "done" ? 1 : 0,
    hours_total: 8,
    hours_done: (8 * percent) / 100,
  };
}

function node(
  id: string,
  kind: PlanNode["kind"],
  title: string,
  parent: string | undefined,
  order: number,
  description = "",
): PlanNode {
  return {
    id,
    project_id: SAMPLE_PROJECT_ID,
    ...(parent != null ? { parent } : {}),
    kind,
    title,
    description,
    stack: kind === "module" ? ["Rust", "axum"] : [],
    paths: [],
    decisions: [],
    order,
    reconciliation_accepted: false,
    created_at: PLAN_NOW_MS - 3 * 86_400_000,
    updated_at: PLAN_NOW_MS - 3_600_000,
  };
}

function view(
  stored: PlanNode,
  status: Progress["status"],
  percent: number,
  role: string,
): NodeView {
  return { node: stored, progress: progress(status, percent), roles: [role] };
}

const NODES: NodeView[] = [
  view(node(PLAN_IDS.root, "product", "Shop API", undefined, 0, "Product root."), "in_progress", 62, "coordinator"),
  view(node(PLAN_IDS.catalog, "area", "Catalog", PLAN_IDS.root, 0), "done", 100, "backend"),
  view(node(PLAN_IDS.orders, "area", "Orders", PLAN_IDS.root, 1), "in_progress", 60, "backend"),
  view(node(PLAN_IDS.accounts, "area", "Accounts", PLAN_IDS.root, 2), "todo", 30, "backend"),
  view(node(PLAN_IDS.admin, "area", "Admin UI", PLAN_IDS.root, 3), "todo", 0, "frontend"),
  view(node(PLAN_IDS.listing, "module", "Listing & filters", PLAN_IDS.catalog, 0), "done", 100, "frontend"),
  view(node(PLAN_IDS.search, "module", "Search", PLAN_IDS.catalog, 1), "done", 100, "backend"),
  view(node(PLAN_IDS.ordersApi, "module", "Orders API", PLAN_IDS.orders, 0, "Public HTTP API for creating and reading orders."), "in_progress", 80, "backend"),
  view(node(PLAN_IDS.payments, "module", "Payments", PLAN_IDS.orders, 1), "needs_you", 60, "backend"),
  view(node(PLAN_IDS.invoices, "module", "Invoices", PLAN_IDS.orders, 2), "todo", 30, "backend"),
  view(node(PLAN_IDS.orderModel, "feature", "Order model", PLAN_IDS.ordersApi, 0), "done", 100, "backend"),
  view(node(PLAN_IDS.rest, "feature", "REST handlers", PLAN_IDS.ordersApi, 1), "in_progress", 70, "backend"),
  view(node(PLAN_IDS.checkout, "feature", "Checkout UI", PLAN_IDS.ordersApi, 2), "needs_you", 40, "frontend"),
  view(node(PLAN_IDS.auth, "module", "Auth & sessions", PLAN_IDS.accounts, 0), "in_progress", 60, "backend"),
  view(node(PLAN_IDS.profiles, "module", "Profiles", PLAN_IDS.accounts, 1), "todo", 0, "backend"),
  view(node(PLAN_IDS.nestedFeature, "feature", "Session store", PLAN_IDS.auth, 0), "todo", 0, "backend"),
  view(node(PLAN_IDS.nestedChild, "feature", "Token cache", PLAN_IDS.nestedFeature, 0), "todo", 0, "backend"),
];

const LIVE_NODES: NodeView[] = [
  view(node(PLAN_IDS.dashboard, "module", "Dashboard", PLAN_IDS.admin, 0), "todo", 0, "frontend"),
  view(node(PLAN_IDS.ordersTable, "module", "Orders table", PLAN_IDS.admin, 1), "todo", 0, "frontend"),
];

const EDGES: PlanEdge[] = [
  { from: PLAN_IDS.rest, to: PLAN_IDS.orderModel, kind: "depends_on" },
  { from: PLAN_IDS.payments, to: PLAN_IDS.ordersApi, kind: "depends_on" },
];

function phase(
  id: string,
  number: number,
  name: string,
  goal: string,
  exit: readonly string[],
): PlanPhase {
  return {
    id,
    project_id: SAMPLE_PROJECT_ID,
    number,
    name,
    goal,
    exit_criteria: [...exit],
    created_at: PLAN_NOW_MS,
  };
}

function task(
  id: string,
  title: string,
  role: string,
  phaseId: string,
  status: TaskStatus = { type: "todo" },
): Task {
  return {
    id,
    project_id: SAMPLE_PROJECT_ID,
    phase_id: phaseId,
    title,
    spec: { description: "", steps: [], files: [], acceptance: [] },
    role,
    status,
    depends_on: [],
    active_ms: 0,
  };
}

function forecast(
  confidence: Forecast["confidence"],
  p50: number,
  p85: number,
): Forecast {
  return { p50_hours: p50, p85_hours: p85, samples: 8, confidence };
}

export const SAMPLE_PHASES: PlanPhase[] = [
  phase(PHASE_IDS.foundations, 1, "Foundations", "schema, catalog, CI", [
    "catalog endpoints live",
    "CI green on main",
  ]),
  phase(PHASE_IDS.orders, 2, "Orders & payments", "customers can place orders", [
    "checkout e2e green",
    "payments webhook verified",
  ]),
  phase(PHASE_IDS.admin, 3, "Admin", "staff can manage orders", [
    "admin dashboard behind SSO",
  ]),
  phase(PHASE_IDS.handover, 4, "Handover", "ops can run the shop", [
    "runbook published",
  ]),
];

export const SAMPLE_TASKS: Task[] = [
  task(TASK_IDS.schema, "Postgres schema", "backend", PHASE_IDS.foundations, {
    type: "done",
  }),
  task(TASK_IDS.ordersApi, "Orders API", "backend", PHASE_IDS.orders, {
    type: "in_progress",
  }),
  task(TASK_IDS.checkout, "Checkout UI", "frontend", PHASE_IDS.orders, {
    type: "review",
  }),
  task(TASK_IDS.admin, "Admin dashboard shell", "frontend", PHASE_IDS.admin),
];

export const SAMPLE_PHASE_VIEWS: PhaseView[] = [
  {
    phase: SAMPLE_PHASES[0]!,
    progress: progress("done", 100),
    forecast: forecast("high", 2, 3),
  },
  {
    phase: SAMPLE_PHASES[1]!,
    progress: progress("in_progress", 55),
    forecast: forecast("low", 12, 18),
  },
  {
    phase: SAMPLE_PHASES[2]!,
    progress: progress("todo", 0),
    forecast: forecast("medium", 6, 9),
  },
  {
    phase: SAMPLE_PHASES[3]!,
    progress: progress("empty", 0),
  },
];

export const NODE_TASKS: Record<string, readonly string[]> = {
  [PLAN_IDS.listing]: [TASK_IDS.schema],
  [PLAN_IDS.search]: [TASK_IDS.schema],
  [PLAN_IDS.ordersApi]: [TASK_IDS.ordersApi],
  [PLAN_IDS.checkout]: [TASK_IDS.checkout],
  [PLAN_IDS.dashboard]: [TASK_IDS.admin],
};

export function samplePlanOverview(live = false): PlanOverview {
  const nodes = live ? [...NODES, ...LIVE_NODES] : [...NODES];
  return {
    nodes,
    edges: EDGES,
    phases: SAMPLE_PHASE_VIEWS,
    product: progress("in_progress", 62),
    product_forecast: forecast("medium", 20, 28),
  };
}

export function emptyPlanOverview(): PlanOverview {
  return {
    nodes: [],
    edges: [],
    phases: [],
    product: progress("empty", 0),
  };
}

export function planOverviewWithoutPhases(): PlanOverview {
  return {
    ...samplePlanOverview(),
    phases: [],
  };
}

export function planOverviewWithoutForecast(): PlanOverview {
  const overview = samplePlanOverview();
  return {
    ...overview,
    phases: overview.phases.map((view) =>
      view.phase.id === PHASE_IDS.admin
        ? { phase: view.phase, progress: view.progress }
        : view,
    ),
  };
}
export const BUSY_AGENTS = {
  frontend: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
  backend: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
} as const;

export function busyTaskId(phase: number, index: number): string {
  return `40000000-0000-4000-8000-${String(phase * 1000 + index).padStart(12, "0")}`;
}

type BusyTask = readonly [string, TaskStatus["type"], (keyof typeof BUSY_AGENTS)?];

function tasksOf(
  phaseNumber: number,
  phaseId: string,
  titles: readonly BusyTask[],
): Task[] {
  return titles.map(([title, type, agent], index) => ({
    ...task(
      busyTaskId(phaseNumber, index),
      title,
      agent ?? "backend",
      phaseId,
      (type === "blocked" ? { type, reason: "waits for keys" } : { type }) as TaskStatus,
    ),
    ...(agent != null ? { assignee: BUSY_AGENTS[agent] } : {}),
  }));
}

const finished = (area: string, count: number): BusyTask[] =>
  Array.from({ length: count }, (_, index): BusyTask => [`${area} step ${index + 1}`, "done"]);

/** A project under way: two unfinished phases and 30 tasks in the current one. */
export const BUSY_TASKS: Task[] = [
  ...tasksOf(1, PHASE_IDS.foundations, [
    ...finished("Foundations", 14),
    ["Cache catalog pages", "todo"],
    ["Pin the toolchain", "todo"],
    ["Document the schema", "todo"],
  ]),
  ...tasksOf(2, PHASE_IDS.orders, [
    ["Refund endpoint", "todo"],
    ...finished("Orders", 25),
    ["Orders API", "in_progress", "backend"],
    ["Checkout UI", "review", "frontend"],
    ["Payment webhooks", "in_progress", "backend"],
    ["Invoice emails", "todo"],
    ["Old payment form", "cancelled"],
  ]),
  ...tasksOf(3, PHASE_IDS.admin, [["Admin dashboard shell", "todo"]]),
];

export function busyPlanOverview(): PlanOverview {
  const percents = [82, 81, 0];
  return {
    ...samplePlanOverview(),
    phases: SAMPLE_PHASE_VIEWS.map((view, index) =>
      index < percents.length
        ? {
            ...view,
            progress: progress(percents[index] === 0 ? "todo" : "in_progress", percents[index]!),
          }
        : view,
    ),
  };
}

/** Thirteen modules in one column that depend on each other, as a real project's plan had. */
export function columnPlanOverview(): PlanOverview {
  const id = (index: number): string =>
    `50000000-0000-4000-8000-${String(index).padStart(12, "0")}`;
  const names = [
    "Domain types",
    "Wire protocol",
    "Store",
    "Runtime",
    "Providers",
    "Application services",
    "Agent tools",
    "Server",
    "Daemon and CLI",
    "Remote devices",
    "Code index",
    "Desktop app",
    "Release tooling",
  ];
  const links: readonly (readonly [number, number])[] = [
    [1, 0], [2, 0], [3, 0], [4, 3], [5, 2], [6, 5], [7, 1], [8, 7], [9, 1], [10, 0], [11, 1], [12, 8],
  ];
  return {
    ...samplePlanOverview(),
    nodes: [
      view(node(PLAN_IDS.root, "product", "Agent Space", undefined, 0), "in_progress", 62, "coordinator"),
      ...names.map((name, index) =>
        view(node(id(index), "module", name, PLAN_IDS.root, index), index < 6 ? "done" : "in_progress", index < 6 ? 100 : 40, "backend"),
      ),
    ],
    edges: links.map(([from, to]) => ({ from: id(from), to: id(to), kind: "depends_on" as const })),
  };
}
