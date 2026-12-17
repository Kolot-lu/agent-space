import type { CommandRun } from "../../generated";
import { isHeavyClass, isKillableHeavy } from "./state";

/**
 * Killable running commands for the Ask dialog, heaviest first then newest.
 */
export function listKillableRuns(runs: readonly CommandRun[]): CommandRun[] {
  const killable = runs.filter(
    (run) =>
      run.status.type === "running" &&
      run.origin !== "observed",
  );
  return killable.sort(compareKillable);
}

/**
 * Id of the newest running heavy among killable rows (preselection).
 */
export function newestHeavyId(runs: readonly CommandRun[]): string | null {
  let best: CommandRun | null = null;
  for (const run of runs) {
    if (!isKillableHeavy(run)) {
      continue;
    }
    if (best == null || startedAt(run) > startedAt(best)) {
      best = run;
    }
  }
  return best?.id ?? null;
}

function compareKillable(a: CommandRun, b: CommandRun): number {
  const rss = (b.peak_rss_bytes ?? -1) - (a.peak_rss_bytes ?? -1);
  if (rss !== 0) {
    return rss;
  }
  return startedAt(b) - startedAt(a);
}

function startedAt(run: CommandRun): number {
  return run.started_at ?? run.queued_at;
}

/**
 * True when at least one killable heavy run is present.
 */
export function hasKillableHeavy(runs: readonly CommandRun[]): boolean {
  return runs.some(isKillableHeavy);
}

/**
 * Heavy runs among a killable list (for counts).
 */
export function countKillableHeavy(runs: readonly CommandRun[]): number {
  let count = 0;
  for (const run of runs) {
    if (isKillableHeavy(run)) {
      count += 1;
    }
  }
  return count;
}

export { isHeavyClass };
