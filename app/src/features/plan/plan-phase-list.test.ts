import { expect, test } from "nsh/test";
import type { PhaseView } from "../../generated";
import {
  orderedPlanPhases,
  planPhaseExitText,
  planPhaseLabel,
} from "./plan-phase-list";

function view(
  id: string,
  number: number,
  name: string,
  exit: readonly string[],
): PhaseView {
  return {
    phase: {
      id,
      project_id: "11111111-1111-4111-8111-111111111111",
      number,
      name,
      goal: "goal",
      exit_criteria: [...exit],
      created_at: 0,
    },
    progress: {
      status: "todo",
      percent: 0,
      tasks_total: 0,
      tasks_done: 0,
      hours_total: 0,
      hours_done: 0,
    },
  };
}

test("ordered phases sort by number then id", () => {
  const ordered = orderedPlanPhases([
    view("b", 2, "Second", []),
    view("a", 1, "First", ["done"]),
    view("c", 2, "Also second", []),
  ]);
  expect(ordered.map((item) => item.phase.id)).toEqual(["a", "b", "c"]);
});

test("phase label and exit text match the filter and the row", () => {
  const phase = view("a", 1, "Foundations", ["CI green", " catalog live "]);
  expect(planPhaseLabel(phase)).toBe("1 · Foundations");
  expect(planPhaseExitText(phase)).toBe("CI green; catalog live");
});
