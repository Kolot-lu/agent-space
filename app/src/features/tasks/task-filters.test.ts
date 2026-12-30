import { expect, test } from "nsh/test";
import type { PlanPhase, Task } from "../../generated";
import { groupTasksByStatus } from "./group-tasks";
import {
  FILTER_ALL,
  NO_FILTERS,
  UNASSIGNED,
  assigneeOptions,
  effectiveFilters,
  filterTasks,
  isFiltering,
  nodeOptions,
  onlyVisible,
  phaseOptions,
  roleOptions,
  visibleTaskIds,
  type TaskFilters,
  type TaskNodeMap,
} from "./task-filters";

const PROJECT = "11111111-1111-4111-8111-111111111111";

function task(id: string, role: string, phase?: string, status: Task["status"] = { type: "todo" }): Task {
  return {
    id,
    project_id: PROJECT,
    ...(phase != null ? { phase_id: phase } : {}),
    title: id,
    spec: { description: "", steps: [], files: [], acceptance: [] },
    role,
    status,
    depends_on: [],
    active_ms: 0,
  };
}

function phase(id: string, number: number, name: string): PlanPhase {
  return { id, project_id: PROJECT, number, name, goal: "", exit_criteria: [], created_at: 0 };
}

const TASKS = [
  task("a", "backend", "p1"),
  task("b", "frontend", "p1"),
  task("c", "backend", "p2", { type: "done" }),
  task("d", "tests"),
];
const NODE_MAP: TaskNodeMap = new Map([
  ["a", ["n1"]],
  ["b", ["n1", "n2"]],
  ["c", ["n2"]],
]);

function ids(filters: Partial<TaskFilters>): string[] {
  return filterTasks(TASKS, { ...NO_FILTERS, ...filters }, NODE_MAP).map((t) => t.id);
}

test("All filters keep every task", () => {
  expect(ids({})).toEqual(["a", "b", "c", "d"]);
  expect(isFiltering(NO_FILTERS)).toBe(false);
});

test("each filter narrows on its own", () => {
  expect(ids({ phase: "p1" })).toEqual(["a", "b"]);
  expect(ids({ role: "backend" })).toEqual(["a", "c"]);
  expect(ids({ node: "n2" })).toEqual(["b", "c"]);
});

test("filters combine with AND", () => {
  expect(ids({ phase: "p1", role: "backend" })).toEqual(["a"]);
  expect(ids({ role: "backend", node: "n2" })).toEqual(["c"]);
  expect(ids({ phase: "p1", role: "frontend", node: "n1" })).toEqual(["b"]);
  expect(ids({ phase: "p2", role: "frontend" })).toEqual([]);
});

test("unknown ids match nothing and tasks without a node never match a node", () => {
  expect(ids({ phase: "missing" })).toEqual([]);
  expect(ids({ role: "ops" })).toEqual([]);
  expect(ids({ node: "missing" })).toEqual([]);
  expect(ids({ node: "n1" })).not.toContain("d");
});

test("visible ids are null without filters and a set with them", () => {
  expect(visibleTaskIds(TASKS, NO_FILTERS, NODE_MAP)).toBeNull();
  expect(visibleTaskIds(null, { ...NO_FILTERS, role: "tests" }, NODE_MAP)).toBeNull();
  const visible = visibleTaskIds(TASKS, { ...NO_FILTERS, role: "tests" }, NODE_MAP);
  expect([...(visible ?? [])]).toEqual(["d"]);
  expect(onlyVisible(TASKS, visible)?.map((t) => t.id)).toEqual(["d"]);
  expect(onlyVisible(TASKS, null)).toBe(TASKS);
  expect(onlyVisible(null, visible)).toBeNull();
});

test("board counts follow the filtered tasks", () => {
  const shown = filterTasks(TASKS, { ...NO_FILTERS, role: "backend" }, NODE_MAP);
  const counts = groupTasksByStatus(shown).map((c) => [c.id, c.tasks.length]);
  expect(counts).toEqual([
    ["todo", 1],
    ["in_progress", 0],
    ["review", 0],
    ["done", 1],
  ]);
});

test("phase options are in plan order with n · Name labels", () => {
  const options = phaseOptions([phase("p3", 3, "Admin"), phase("p1", 1, "Foundations"), phase("p2", 2, "Orders & payments")]);
  expect(options.map((o) => o.label)).toEqual([
    "All phases",
    "1 · Foundations",
    "2 · Orders & payments",
    "3 · Admin",
  ]);
  expect(options[0]?.value).toBe(FILTER_ALL);
  expect(phaseOptions([]).map((o) => o.label)).toEqual(["All phases"]);
});

test("role options list occurring roles sorted without duplicates", () => {
  const options = roleOptions([...TASKS, task("e", "")]);
  expect(options.map((o) => o.label)).toEqual(["All roles", "backend", "frontend", "tests"]);
});

test("node options list only nodes that have tasks, sorted by title", () => {
  const nodes = [
    { id: "n2", title: "Payments" },
    { id: "n1", title: "Orders API" },
    { id: "n3", title: "Empty node" },
  ];
  expect(nodeOptions(nodes, NODE_MAP).map((o) => o.label)).toEqual([
    "All nodes",
    "Orders API",
    "Payments",
  ]);
  expect(nodeOptions(nodes, new Map()).map((o) => o.label)).toEqual(["All nodes"]);
});

test("a selection that left the option list falls back to All", () => {
  const options = {
    phases: phaseOptions([phase("p1", 1, "Foundations")]),
    roles: roleOptions(TASKS),
    nodes: nodeOptions([{ id: "n1", title: "Orders API" }], NODE_MAP),
    assignees: assigneeOptions([], []),
  };
  expect(effectiveFilters({ ...NO_FILTERS, phase: "p1", role: "backend", node: "n1" }, options)).toEqual({
    ...NO_FILTERS,
    phase: "p1",
    role: "backend",
    node: "n1",
  });
  expect(effectiveFilters({ ...NO_FILTERS, phase: "gone", role: "ops", node: "n9" }, options)).toEqual(NO_FILTERS);
});

test("search matches title or id; assignee filters by agent or unassigned; filters combine", () => {
  const owned: Task[] = [
    { ...task("order-1", "backend"), title: "Order export", assignee: "agent-1" },
    { ...task("order-2", "backend"), title: "Cart page" },
    { ...task("pay-3", "tests"), title: "Order tests", assignee: "agent-1" },
  ];
  const ids = (filters: Partial<TaskFilters>) =>
    filterTasks(owned, { ...NO_FILTERS, ...filters }, new Map()).map((t) => t.id);
  expect(ids({ query: "order" })).toEqual(["order-1", "order-2", "pay-3"]);
  expect(ids({ query: "EXPORT" })).toEqual(["order-1"]);
  expect(ids({ query: "pay-" })).toEqual(["pay-3"]);
  expect(ids({ assignee: "agent-1" })).toEqual(["order-1", "pay-3"]);
  expect(ids({ assignee: UNASSIGNED })).toEqual(["order-2"]);
  expect(ids({ assignee: "agent-1", role: "tests", query: "order" })).toEqual(["pay-3"]);
  expect(isFiltering({ ...NO_FILTERS, query: "  " })).toBe(false);
  expect(isFiltering({ ...NO_FILTERS, query: "x" })).toBe(true);
  expect(isFiltering({ ...NO_FILTERS, assignee: UNASSIGNED })).toBe(true);
});

test("assignee options list unassigned and the agents that have tasks", () => {
  const agents = [
    { id: "agent-2", name: "zed" },
    { id: "agent-1", name: "alpha" },
    { id: "agent-3", name: "idle-one" },
  ] as unknown as Parameters<typeof assigneeOptions>[1];
  const options = assigneeOptions(
    [
      { ...task("a", "x"), assignee: "agent-1" },
      { ...task("b", "x"), assignee: "agent-2" },
    ],
    agents,
  );
  expect(options.map((o) => o.label)).toEqual(["All assignees", "Unassigned", "alpha", "zed"]);
});
