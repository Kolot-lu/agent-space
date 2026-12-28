import type {
  FindingSeverityDto,
  ReviewStateDto,
  ReviewVerdictDto,
} from "../../generated";

export const REVIEWER_HEADING = "Reviewer";
export const REVIEWER_TITLE = "Reviewer agent";
export const REVIEWER_SUBTITLE =
  "Reviews every task before it reaches you or the coordinator.";
export const REVIEWER_SUGGESTED = "Suggested";
export const REVIEWER_NOTE =
  "Use a different model than the authors. With no choice, Kolot Agent Space picks a ready provider other than the author's.";
export const REVIEWER_SAVE = "Save";
export const REVIEWER_QUEUED = "Reviewer queued";
export const REVIEWER_RUNNING = "Reviewer is checking this task";
export const REVIEWER_CANCELLED = "Review cancelled";
export const REVIEWER_LOOKS_GOOD = "Looks good";
export const REVIEWER_CHANGES = "Changes requested";
export const REVIEWER_DECIDE_NOTE = "Deciding now cancels the review.";

/** Verdict chip label. */
export function verdictLabel(verdict: ReviewVerdictDto): string {
  return verdict === "approve" ? REVIEWER_LOOKS_GOOD : REVIEWER_CHANGES;
}

/** Severity chip label. */
export function severityLabel(severity: FindingSeverityDto): string {
  if (severity === "blocker") {
    return "Blocker";
  }
  if (severity === "major") {
    return "Major";
  }
  if (severity === "minor") {
    return "Minor";
  }
  return "Nit";
}

/** State line for queued / running / cancelled; Done uses the verdict chip. */
export function reviewStateLine(state: ReviewStateDto): string | null {
  if (state.kind === "pending") {
    return REVIEWER_QUEUED;
  }
  if (state.kind === "running") {
    return REVIEWER_RUNNING;
  }
  if (state.kind === "cancelled") {
    return REVIEWER_CANCELLED;
  }
  return null;
}

/** `file:line` when a finding names a location. */
export function findingPlace(
  file: string | undefined,
  line: number | undefined,
): string | null {
  if (file == null || file === "") {
    return null;
  }
  if (line == null) {
    return file;
  }
  return `${file}:${line}`;
}

/** True when Approve / Send back would cancel this review. */
export function reviewIsOpen(state: ReviewStateDto): boolean {
  return state.kind === "pending" || state.kind === "running";
}
