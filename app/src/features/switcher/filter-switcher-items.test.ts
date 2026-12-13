import { expect, test } from "nsh/test";
import type { Agent, Task } from "../../generated";
import {
  buildSwitcherItems,
  filterSwitcherItems,
  type SwitcherItem,
} from "./switcher-items";

const AGENTS: readonly Agent[] = [
  {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    project_id: "11111111-1111-4111-8111-111111111111",
    name: "frontend",
    role: "frontend",
    kind: "worker",
    model: { provider: "cursor", model: "gpt-5" },
    permission_mode: "manual",
    status: { type: "running" },
    token_usage: { input: 0, output: 0, cache_read: 0, cache_write: 0 },
  },
  {
    id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    project_id: "11111111-1111-4111-8111-111111111111",
    name: "coordinator",
    role: "coordinator",
    kind: "coordinator",
    model: { provider: "claude", model: "opus" },
    permission_mode: "manual",
    status: { type: "idle" },
    token_usage: { input: 0, output: 0, cache_read: 0, cache_write: 0 },
  },
];

function emptySpec(): Task["spec"] {
  return { description: "", steps: [], files: [], acceptance: [] };
}

const TASKS: readonly Task[] = [
  {
    id: "11111111-1111-4111-8111-111111111101",
    project_id: "11111111-1111-4111-8111-111111111111",
    title: "Orders API",
    spec: emptySpec(),
    role: "backend",
    status: { type: "in_progress" },
    depends_on: [],
    active_ms: 0,
  },
  {
    id: "11111111-1111-4111-8111-111111111102",
    project_id: "11111111-1111-4111-8111-111111111111",
    title: "Checkout UI",
    spec: emptySpec(),
    role: "frontend",
    status: { type: "todo" },
    depends_on: [],
    active_ms: 0,
  },
];

test("filterSwitcherItems empty query keeps every item and group order", () => {
  const items = buildSwitcherItems(AGENTS, TASKS);
  const filtered = filterSwitcherItems(items, "");
  expect(filtered.map((i) => i.group)).toEqual([
    "Screens",
    "Screens",
    "Screens",
    "Screens",
    "Actions",
    "Agents",
    "Agents",
    "Tasks",
    "Tasks",
  ]);
  expect(groupSequence(filtered)).toEqual(["Screens", "Actions", "Agents", "Tasks"]);
  expect(filtered.map((i) => i.label)).toEqual([
    "Feed",
    "Tasks",
    "Messages",
    "Settings",
    "New agent",
    "coordinator",
    "frontend",
    "Checkout UI",
    "Orders API",
  ]);
});

test("filterSwitcherItems is case-insensitive substring", () => {
  const items = buildSwitcherItems(AGENTS, TASKS);
  const filtered = filterSwitcherItems(items, "FEED");
  expect(filtered.map((i) => i.label)).toEqual(["Feed"]);
});

test("filterSwitcherItems matches agent role and task status", () => {
  const items = buildSwitcherItems(AGENTS, TASKS);
  expect(filterSwitcherItems(items, "frontend").map((i) => i.label)).toEqual([
    "frontend",
    "Checkout UI",
  ]);
  expect(filterSwitcherItems(items, "progress").map((i) => i.label)).toEqual([
    "Orders API",
  ]);
});

test("filterSwitcherItems no match returns empty", () => {
  const items = buildSwitcherItems(AGENTS, TASKS);
  expect(filterSwitcherItems(items, "zzznothing")).toEqual([]);
});

function groupSequence(items: readonly SwitcherItem[]): string[] {
  const seen: string[] = [];
  for (const item of items) {
    if (seen[seen.length - 1] !== item.group) {
      seen.push(item.group);
    }
  }
  return seen;
}
