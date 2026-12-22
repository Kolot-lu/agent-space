import type { MergeEntryDto, MergeFailureDto, MergeStepDto } from "../../generated";

/** Live Review-tab copy for one merge-queue entry. */
export function mergeQueueLine(
  entry: MergeEntryDto,
  all: readonly MergeEntryDto[],
): string {
  const named = taskHasManyRepos(entry, all);
  const step = entry.step;
  if (step.type === "queued") {
    return queuedLine(entry, all, named);
  }
  if (step.type === "updating") {
    return named ? `Updating in ${entry.repo_name}` : "Updating";
  }
  if (step.type === "checking") {
    const line = `Running checks ${step.done}/${step.total}`;
    return named ? `${line} in ${entry.repo_name}` : line;
  }
  if (step.type === "advancing") {
    return named ? `Merging in ${entry.repo_name}` : "Merging";
  }
  if (step.type === "sent_back") {
    return failureLine("Sent back", entry.repo_name, step.reason, named);
  }
  if (step.type === "blocked") {
    return failureLine("Blocked", entry.repo_name, step.reason, named);
  }
  if (step.type === "merged") {
    return named ? `Merged in ${entry.repo_name}` : "Merged";
  }
  return named ? `Cancelled in ${entry.repo_name}` : "Cancelled";
}

/** Whether Retry is offered for this step. */
export function canRetryMerge(step: MergeStepDto): boolean {
  return step.type === "blocked";
}

/** Whether Cancel is offered for this step. */
export function canCancelMerge(step: MergeStepDto): boolean {
  return step.type !== "merged" && step.type !== "sent_back" && step.type !== "cancelled";
}

function queuedLine(
  entry: MergeEntryDto,
  all: readonly MergeEntryDto[],
  named: boolean,
): string {
  const position = queuePosition(entry, all);
  if (named) {
    return `Queued for merge (#${position} in ${entry.repo_name})`;
  }
  return `Queued for merge (#${position})`;
}

function failureLine(
  prefix: string,
  repoName: string,
  reason: MergeFailureDto,
  named: boolean,
): string {
  const detail = failureText(reason);
  if (named) {
    return `${prefix} in ${repoName}: ${detail}`;
  }
  return `${prefix}: ${detail}`;
}

function taskHasManyRepos(
  entry: MergeEntryDto,
  all: readonly MergeEntryDto[],
): boolean {
  const repos = new Set(
    all
      .filter((item) => item.task === entry.task && item.step.type !== "cancelled")
      .map((item) => item.repo),
  );
  return repos.size > 1;
}

function queuePosition(
  entry: MergeEntryDto,
  all: readonly MergeEntryDto[],
): number {
  const queued = all
    .filter((item) => item.repo === entry.repo && item.step.type === "queued")
    .slice()
    .sort((left, right) => left.queued_at - right.queued_at);
  const index = queued.findIndex((item) => item.id === entry.id);
  return index >= 0 ? index + 1 : 1;
}

/** Plain reason for a failed merge step, without a command-run id. */
export function failureText(reason: MergeFailureDto): string {
  if (reason.type === "conflicts") {
    return `conflicts in ${reason.files.join(", ")}`;
  }
  if (reason.type === "check_failed") {
    return `check ${reason.check} failed`;
  }
  if (reason.type === "target_dirty") {
    return `target dirty: ${reason.files.join(", ")}`;
  }
  if (reason.type === "target_moving") {
    return "target kept moving";
  }
  return reason.message;
}
