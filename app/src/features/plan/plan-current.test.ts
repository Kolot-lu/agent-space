import { expect, test } from "nsh/test";
import type { PhaseView, ReportDto, Task, TaskStatus } from "../../generated";
import { currentPhase, nowSummary, phaseTasks } from "./plan-current";

function phase(number: number, status: PhaseView["progress"]["status"] = "in_progress"): PhaseView {
  return {
    phase: {
      id: `p${number}`,
      project_id: "project",
      number,
      name: `Phase ${number}`,
      goal: "",
      exit_criteria: [],
      created_at: 0,
    },
    progress: { status, percent: 50, tasks_total: 1, tasks_done: 0, hours_total: 0, hours_done: 0 },
  };
}

function task(id: string, phaseId: string, type: TaskStatus["type"]): Task {
  return {
    id,
    project_id: "project",
    phase_id: phaseId,
    title: id,
    spec: { description: "", steps: [], files: [], acceptance: [] },
    role: "backend",
    status: { type } as TaskStatus,
    depends_on: [],
    active_ms: 0,
  };
}

function report(taskId: string, at: number): ReportDto {
  return {
    id: `r-${taskId}`,
    project: "project",
    agent: "agent",
    task: taskId,
    outcome: "done" as ReportDto["outcome"],
    summary: "",
    files_changed: [],
    learnings: [],
    created_at: at,
  };
}

const current = (phases: PhaseView[], tasks: Task[], reports: ReportDto[] = []) =>
  currentPhase(phases, tasks, reports)?.phase.id ?? null;

test("of several unfinished phases the one being worked on is current", () => {
  const phases = [phase(2), phase(1)];
  const tasks = [task("a", "p1", "todo"), task("b", "p2", "in_progress")];
  expect(current(phases, tasks)).toBe("p2");
});

test("with work in several phases, or in none, the one that reported work last is current", () => {
  const phases = [phase(1), phase(2), phase(3)];
  const active = [
    task("a", "p1", "review"),
    task("b", "p2", "in_progress"),
    task("c", "p2", "done"),
    task("d", "p3", "todo"),
  ];
  expect(current(phases, active, [report("a", 10), report("c", 20), report("d", 30)])).toBe("p2");
  const idle = [task("a", "p1", "todo"), task("b", "p2", "done"), task("c", "p2", "todo")];
  expect(current(phases, idle, [report("b", 20)])).toBe("p2");
  expect(current(phases, idle)).toBe("p1");
});

test("there is no current phase when everything is done, dropped or empty", () => {
  expect(current([phase(1, "done")], [task("a", "p1", "done")])).toBe(null);
  expect(current([phase(1)], [task("a", "p1", "cancelled")])).toBe(null);
  expect(current([], [])).toBe(null);
  expect(current([phase(1, "empty")], [])).toBe(null);
});

test("left and next are counted from open tasks, from the current phase on", () => {
  const phases = [phase(1), phase(2)];
  const tasks = [
    task("early", "p1", "todo"),
    task("running", "p2", "in_progress"),
    task("checked", "p2", "review"),
    task("stuck", "p2", "blocked"),
    task("finished", "p2", "done"),
    task("dropped", "p2", "cancelled"),
  ];
  const now = nowSummary(phases, tasks, [], []);
  expect([now?.left, now?.inProgress, now?.inReview, now?.next?.id]).toEqual([3, 1, 1, "early"]);
  expect(phaseTasks(tasks, "p2").open.map((item) => item.id)).toEqual(["running", "checked", "stuck"]);
});
