import { expect, test } from "nsh/test";
import type { Task, TaskStatus } from "../../generated";
import {
  countOpenTasks,
  groupTasksByStatus,
  upsertTask,
} from "./group-tasks";

const PROJECT = "11111111-1111-4111-8111-111111111111";

function task(
  id: string,
  status: TaskStatus,
  title: string = id,
): Task {
  return {
    id,
    project_id: PROJECT,
    title,
    spec: {
      description: "",
      steps: [],
      files: [],
      acceptance: [],
    },
    role: "backend",
    status,
    depends_on: [],
    active_ms: 0,
  };
}

test("groupTasksByStatus puts every status in the right column", () => {
  const tasks = [
    task("t1", { type: "todo" }),
    task("t2", { type: "in_progress" }),
    task("t3", { type: "review" }),
    task("t4", { type: "done" }),
    task("t5", { type: "blocked", resume_to: "todo" }),
  ];
  const columns = groupTasksByStatus(tasks);
  expect(columns.map((c) => c.id)).toEqual([
    "todo",
    "in_progress",
    "review",
    "done",
    "blocked",
  ]);
  expect(columns[0].tasks.map((t) => t.id)).toEqual(["t1"]);
  expect(columns[1].tasks.map((t) => t.id)).toEqual(["t2"]);
  expect(columns[2].tasks.map((t) => t.id)).toEqual(["t3"]);
  expect(columns[3].tasks.map((t) => t.id)).toEqual(["t4"]);
  expect(columns[4].tasks.map((t) => t.id)).toEqual(["t5"]);
});

test("groupTasksByStatus omits Blocked when empty", () => {
  const columns = groupTasksByStatus([
    task("t1", { type: "todo" }),
    task("t2", { type: "done" }),
  ]);
  expect(columns.map((c) => c.id)).toEqual([
    "todo",
    "in_progress",
    "review",
    "done",
  ]);
  expect(columns.every((c) => c.id !== "blocked")).toBe(true);
});

test("upsertTask inserts new and replaces existing by id", () => {
  const a = task("a", { type: "todo" }, "A");
  const b = task("b", { type: "todo" }, "B");
  const withBoth = upsertTask([a], b);
  expect(withBoth.map((t) => t.id)).toEqual(["a", "b"]);
  const moved = upsertTask(withBoth, {
    ...b,
    status: { type: "in_progress" },
    title: "B2",
  });
  expect(moved).toHaveLength(2);
  expect(moved[1].title).toBe("B2");
  expect(moved[1].status.type).toBe("in_progress");
});

test("countOpenTasks excludes done and cancelled", () => {
  expect(
    countOpenTasks([
      task("a", { type: "todo" }),
      task("b", { type: "done" }),
      task("c", { type: "blocked", resume_to: "review" }),
      task("d", { type: "cancelled" }),
    ]),
  ).toBe(2);
});
