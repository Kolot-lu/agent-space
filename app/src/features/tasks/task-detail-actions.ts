import type { DaemonClient } from "../../api";
import {
  approveTask,
  errorMessage,
  getTaskReview,
  sendBackTask,
} from "../../api";
import type { ApproveOutcome, ReviewTarget, Task } from "../../generated";
import { SEND_BACK_MAX } from "./review-send-back";

export type DetailTab =
  | "spec"
  | "context"
  | "report"
  | "review"
  | "checkpoints"
  | "timeline";

export type ReviewLoadSignals = {
  readonly tab: { (): DetailTab; set(v: DetailTab): void };
  readonly reviewTarget: {
    (): ReviewTarget | null;
    set(v: ReviewTarget | null): void;
  };
  readonly reviewLoading: { (): boolean; set(v: boolean): void };
  readonly reviewError: { (): string | null; set(v: string | null): void };
  /** Other unapproved tasks whose work may be part of the diff. */
  readonly mayInclude: {
    (): readonly string[];
    set(v: readonly string[]): void;
  };
  readonly loadedFingerprint: {
    (): string | null;
    set(v: string | null): void;
  };
};

export type ReviewFetchOptions = {
  readonly force?: boolean;
  readonly fingerprint: string;
};

/**
 * Loads review details when the Review tab is open or the task is in Review.
 * Pass `force` after approve / send-back; fingerprint changes also refetch.
 */
export async function loadReviewIfNeeded(
  client: DaemonClient,
  task: Task,
  signals: ReviewLoadSignals,
  options: ReviewFetchOptions,
): Promise<void> {
  const need =
    signals.tab() === "review" || task.status.type === "review";
  if (!need) {
    return;
  }
  const cached = signals.loadedFingerprint();
  if (
    !options.force &&
    cached === options.fingerprint &&
    signals.reviewTarget() != null
  ) {
    return;
  }
  if (signals.reviewLoading()) {
    return;
  }
  signals.reviewLoading.set(true);
  signals.reviewError.set(null);
  try {
    const review = await getTaskReview(client, task.id);
    signals.reviewTarget.set(review.target);
    signals.mayInclude.set(review.may_include ?? []);
    signals.loadedFingerprint.set(options.fingerprint);
  } catch (err) {
    signals.reviewError.set(errorMessage(err));
    signals.reviewTarget.set(null);
    signals.mayInclude.set([]);
    signals.loadedFingerprint.set(null);
  } finally {
    signals.reviewLoading.set(false);
  }
}

/**
 * Calls approve, stores the outcome, then optionally refetches review.
 */
export async function runApprove(
  client: DaemonClient,
  task: Task,
  signals: {
    readonly outcome: {
      (): ApproveOutcome | null;
      set(v: ApproveOutcome | null): void;
    };
    readonly busy: { (): boolean; set(v: boolean): void };
    readonly actionError: { (): string | null; set(v: string | null): void };
  },
  refetch: () => Promise<void>,
): Promise<void> {
  if (signals.busy()) {
    return;
  }
  signals.busy.set(true);
  signals.actionError.set(null);
  try {
    signals.outcome.set(await approveTask(client, task.id));
    await refetch();
  } catch (err) {
    signals.actionError.set(errorMessage(err));
  } finally {
    signals.busy.set(false);
  }
}

/**
 * Validates and sends a send-back comment, then refetches review.
 */
export async function runSendBack(
  client: DaemonClient,
  task: Task,
  signals: {
    readonly comment: { (): string; set(v: string): void };
    readonly busy: { (): boolean; set(v: boolean): void };
    readonly sendError: { (): string | null; set(v: string | null): void };
    readonly actionError: { (): string | null; set(v: string | null): void };
    readonly outcome: {
      (): ApproveOutcome | null;
      set(v: ApproveOutcome | null): void;
    };
  },
  refetch: () => Promise<void>,
): Promise<void> {
  const trimmed = signals.comment().trim();
  if (trimmed.length === 0) {
    signals.sendError.set("Add a comment before sending back.");
    return;
  }
  if (signals.comment().length > SEND_BACK_MAX) {
    signals.sendError.set(
      `Comment must be at most ${SEND_BACK_MAX} characters.`,
    );
    return;
  }
  if (signals.busy()) {
    return;
  }
  signals.busy.set(true);
  signals.sendError.set(null);
  signals.actionError.set(null);
  try {
    await sendBackTask(client, task.id, trimmed);
    signals.comment.set("");
    signals.outcome.set(null);
    await refetch();
  } catch (err) {
    signals.actionError.set(errorMessage(err));
  } finally {
    signals.busy.set(false);
  }
}
