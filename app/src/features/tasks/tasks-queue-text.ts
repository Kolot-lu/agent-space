import type {
  CommandId,
  MergeEntryDto,
  MergeStepDto,
  ProjectRepo,
  Task,
} from "../../generated";
import { formatClockHm, type StatusKind } from "../../ui";
import {
  canCancelMerge,
  canRetryMerge,
  failureText,
} from "./review-merge-queue-text";

export { canCancelMerge, canRetryMerge };

export type QueueStepChip = {
  readonly label: string;
  readonly selected: boolean;
  readonly failed: boolean;
  readonly done: boolean;
};

export type QueueSection = {
  readonly repo: ProjectRepo;
  readonly entries: readonly MergeEntryDto[];
  readonly optedIn: boolean;
};

/** Intro under the Tasks title on the Merge queue view. */
export const QUEUE_INTRO =
  "Approved tasks merge one at a time per repository: update onto the current target, run checks, then merge. Conflicts go back to the author.";

/** Copy for a repository that has no merge checks. */
export const NO_CHECKS_COPY =
  "This repository has no merge checks. Approve merges directly into the target branch.";

/** Entries that still belong on the queue screen, oldest first. */
export function visibleQueue(
  entries: readonly MergeEntryDto[],
): MergeEntryDto[] {
  return entries
    .filter((entry) => entry.step.type !== "cancelled")
    .slice()
    .sort(compareQueued);
}

/** How many entries the Merge queue tab should count. */
export function queueCount(entries: readonly MergeEntryDto[]): number {
  return visibleQueue(entries).length;
}

/** Whether approve sends this repository through the merge queue. */
export function repoHasChecks(repo: ProjectRepo): boolean {
  return (repo.merge_checks?.length ?? 0) > 0;
}

/**
 * One section per project repository, plus any queue repo missing from the
 * project snapshot.
 */
export function queueSections(
  repos: readonly ProjectRepo[],
  entries: readonly MergeEntryDto[],
): QueueSection[] {
  const visible = visibleQueue(entries);
  const known = new Set(repos.map((repo) => repo.id));
  const extra = extraRepos(visible, known);
  return [...repos, ...extra].map((repo) => {
    const rows = visible.filter((entry) => entry.repo === repo.id);
    return {
      repo,
      entries: rows,
      optedIn: repoHasChecks(repo) || rows.length > 0,
    };
  });
}

/** 1-based place of `entry` among visible items in the same repository. */
export function queuePlace(
  entry: MergeEntryDto,
  entries: readonly MergeEntryDto[],
): number {
  const row = visibleQueue(entries).filter((item) => item.repo === entry.repo);
  const index = row.findIndex((item) => item.id === entry.id);
  return index >= 0 ? index + 1 : 1;
}

/** Live step label: Queued #n, Updating, Running checks 2/3, … */
export function queueStepLabel(
  entry: MergeEntryDto,
  entries: readonly MergeEntryDto[],
): string {
  const step = entry.step;
  if (step.type === "queued") {
    return `Queued #${queuePlace(entry, entries)}`;
  }
  if (step.type === "updating") {
    return "Updating";
  }
  if (step.type === "checking") {
    return `Running checks ${step.done}/${step.total}`;
  }
  if (step.type === "advancing") {
    return "Merging";
  }
  if (step.type === "merged") {
    return `Merged ${formatClockHm(entry.updated_at)}`;
  }
  if (step.type === "sent_back") {
    return "Sent back";
  }
  if (step.type === "blocked") {
    return "Blocked";
  }
  return "Cancelled";
}

/** Reason shown under Sent back / Blocked, or `null` otherwise. */
export function queueReason(step: MergeStepDto): string | null {
  if (step.type === "sent_back" || step.type === "blocked") {
    return failureText(step.reason);
  }
  return null;
}

/** Failed check run id, when Show output can open it. */
export function queueFailedRun(step: MergeStepDto): CommandId | null {
  if (step.type !== "sent_back" && step.type !== "blocked") {
    return null;
  }
  if (step.reason.type !== "check_failed") {
    return null;
  }
  return step.reason.run;
}

/** Status-pill kind for a queue step. */
export function queueStatusKind(step: MergeStepDto): StatusKind {
  if (step.type === "queued") {
    return "queued";
  }
  if (
    step.type === "updating" ||
    step.type === "checking" ||
    step.type === "advancing"
  ) {
    return "running";
  }
  if (step.type === "merged") {
    return "done";
  }
  if (step.type === "sent_back" || step.type === "blocked") {
    return "failed";
  }
  return "idle";
}

/** Updating / Checks / Merge chips for one entry. */
export function queueStepChips(step: MergeStepDto): QueueStepChip[] {
  const current = currentChip(step);
  const failedAt = failedChip(step);
  const checks = checksChipLabel(step);
  return [
    chip("Updating", 0, current, failedAt, pastUpdating(step)),
    chip(checks, 1, current, failedAt, pastChecking(step)),
    chip(step.type === "merged" ? "Merged" : "Merge", 2, current, failedAt, step.type === "merged"),
  ];
}

/** Task title, matching the board card. */
export function queueTaskTitle(
  taskId: string,
  tasks: readonly Task[] | null,
): string {
  const found = tasks?.find((task) => task.id === taskId);
  if (found != null) {
    return found.title;
  }
  return "Untitled task";
}

/** Whether the Review tab should hide Approve for this task. */
export function taskHoldsQueue(
  taskId: string,
  entries: readonly MergeEntryDto[],
): boolean {
  return entries.some(
    (entry) =>
      entry.task === taskId &&
      entry.step.type !== "merged" &&
      entry.step.type !== "sent_back" &&
      entry.step.type !== "cancelled",
  );
}

/** Secondary note beside a repository chip. */
export function repoQueueNote(section: QueueSection): string {
  if (!section.optedIn) {
    return "No merge checks · approve merges directly";
  }
  const target = section.entries[0]?.target ?? section.repo.default_branch;
  const count = section.entries.length;
  if (count === 0) {
    return `merge into ${target}`;
  }
  return `${count} in queue · merge into ${target}`;
}

/** Label on the Merge queue segment, with a count when the queue is not empty. */
export function queueTabLabel(count: number): string {
  if (count <= 0) {
    return "Merge queue";
  }
  return `Merge queue ${count}`;
}

function extraRepos(
  entries: readonly MergeEntryDto[],
  known: ReadonlySet<string>,
): ProjectRepo[] {
  const extra: ProjectRepo[] = [];
  for (const entry of entries) {
    if (known.has(entry.repo) || extra.some((repo) => repo.id === entry.repo)) {
      continue;
    }
    extra.push({
      id: entry.repo,
      name: entry.repo_name,
      path: "",
      default_branch: entry.target,
    });
  }
  return extra;
}

function compareQueued(left: MergeEntryDto, right: MergeEntryDto): number {
  if (left.queued_at !== right.queued_at) {
    return left.queued_at - right.queued_at;
  }
  return left.id.localeCompare(right.id);
}

function chip(
  label: string,
  index: number,
  current: number,
  failedAt: number,
  done: boolean,
): QueueStepChip {
  return {
    label,
    selected: index === current && failedAt < 0,
    failed: index === failedAt,
    done: done && index !== failedAt,
  };
}

function currentChip(step: MergeStepDto): number {
  if (step.type === "updating") {
    return 0;
  }
  if (step.type === "checking") {
    return 1;
  }
  if (step.type === "advancing" || step.type === "merged") {
    return 2;
  }
  return -1;
}

function failedChip(step: MergeStepDto): number {
  if (step.type !== "sent_back" && step.type !== "blocked") {
    return -1;
  }
  if (step.reason.type === "conflicts") {
    return 0;
  }
  if (step.reason.type === "check_failed") {
    return 1;
  }
  return 2;
}

function checksChipLabel(step: MergeStepDto): string {
  if (step.type === "checking") {
    return `Checks ${step.done}/${step.total}`;
  }
  return "Checks";
}

function pastUpdating(step: MergeStepDto): boolean {
  return step.type === "checking" || pastChecking(step);
}

function pastChecking(step: MergeStepDto): boolean {
  return step.type === "advancing" || step.type === "merged";
}
