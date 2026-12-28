import type { Agent, PhaseView, ReportDto, Task } from "../../generated";
import { orderedPlanPhases } from "./plan-phase-list";

/** Not finished and not dropped. */
export function isOpenTask(task: Task): boolean {
  return task.status.type !== "done" && task.status.type !== "cancelled";
}

function isWorkedOn(task: Task): boolean {
  return task.status.type === "in_progress" || task.status.type === "review";
}

export type PhaseTasks = {
  /** In progress, in review or blocked, then todo. */
  readonly open: readonly Task[];
  readonly done: readonly Task[];
};

export function phaseTasks(tasks: readonly Task[], phase: string): PhaseTasks {
  const own = tasks.filter((task) => task.phase_id === phase);
  const open = own.filter(isOpenTask);
  return {
    open: [
      ...open.filter((task) => task.status.type !== "todo"),
      ...open.filter((task) => task.status.type === "todo"),
    ],
    done: own.filter((task) => task.status.type === "done"),
  };
}

/**
 * The phase the project is at: among unfinished phases with open tasks, one where work is
 * in progress or in review, else any of them. Of several, the one that reported finished
 * work last; without reports, the first in order. `null` when no phase has open tasks.
 */
export function currentPhase(
  phases: readonly PhaseView[],
  tasks: readonly Task[],
  reports: readonly ReportDto[],
): PhaseView | null {
  const unfinished = orderedPlanPhases(phases).filter(
    (view) =>
      view.progress.status !== "done" &&
      tasks.some((task) => task.phase_id === view.phase.id && isOpenTask(task)),
  );
  const active = unfinished.filter((view) =>
    tasks.some((task) => task.phase_id === view.phase.id && isWorkedOn(task)),
  );
  const phaseOfTask = new Map(tasks.map((task) => [task.id, task.phase_id]));
  const lastReport = new Map<string, number>();
  for (const report of reports) {
    const phase = report.task == null ? undefined : phaseOfTask.get(report.task);
    if (phase != null) {
      lastReport.set(phase, Math.max(lastReport.get(phase) ?? 0, report.created_at));
    }
  }
  const at = (view: PhaseView): number => lastReport.get(view.phase.id) ?? 0;
  const pool = active.length > 0 ? active : unfinished;
  return pool.reduce<PhaseView | null>(
    (best, view) => (best == null || at(view) > at(best) ? view : best),
    null,
  );
}

export type NowSummary = {
  readonly phase: PhaseView;
  readonly left: number;
  readonly inProgress: number;
  readonly inReview: number;
  /** Names of the agents on the tasks in progress or in review. */
  readonly workers: readonly string[];
  /** The first task nobody works on yet, from the current phase on. */
  readonly next: Task | null;
};

export function nowSummary(
  phases: readonly PhaseView[],
  tasks: readonly Task[],
  reports: readonly ReportDto[],
  agents: readonly Agent[],
): NowSummary | null {
  const phase = currentPhase(phases, tasks, reports);
  if (phase == null) {
    return null;
  }
  const { open } = phaseTasks(tasks, phase.phase.id);
  const worked = open.filter(isWorkedOn);
  const names = worked.flatMap((task) => {
    const agent = agents.find((item) => item.id === task.assignee);
    return agent == null ? [] : [agent.name];
  });
  const ordered = orderedPlanPhases(phases);
  const from = ordered.findIndex((view) => view.phase.id === phase.phase.id);
  const next = [...ordered.slice(from), ...ordered.slice(0, from)]
    .flatMap((view) => phaseTasks(tasks, view.phase.id).open)
    .find((task) => task.status.type === "todo");
  return {
    phase,
    left: open.length,
    inProgress: worked.filter((task) => task.status.type === "in_progress").length,
    inReview: worked.filter((task) => task.status.type === "review").length,
    workers: [...new Set(names)],
    next: next ?? null,
  };
}
