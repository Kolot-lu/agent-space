import type { UpdateResult, UpdateStatus } from "../../generated";

const NOW_S = 1_798_000_000;

/** Daemon status with sensible defaults; override what the case needs. */
export function sampleStatus(patch: Partial<UpdateStatus> = {}): UpdateStatus {
  return {
    current: "0.7.4",
    phase: "idle",
    available: null,
    progress: null,
    can_install: true,
    cannot_install_reason: null,
    waiting_for: [],
    last_check_at: NOW_S - 3 * 3600,
    last_result: null,
    settings: { check: true, install: "when_idle" },
    ...patch,
  };
}

export const READY = sampleStatus({ phase: "ready", available: "0.8.0" });
export const DRAINING = sampleStatus({
  phase: "draining",
  available: "0.8.0",
  waiting_for: ["agent-a", "agent-b", "agent-c"],
});
export const DOWNLOADING = sampleStatus({
  phase: "downloading",
  available: "0.8.0",
  progress: { done_bytes: 21_000_000, total_bytes: 48_000_000 },
});
export const APPLYING = sampleStatus({ phase: "applying", available: "0.8.0" });

export function resultStatus(
  outcome: UpdateResult["outcome"],
  notResumed: string[] = [],
): UpdateStatus {
  return sampleStatus({
    current: outcome.type === "applied" ? "0.8.0" : "0.7.4",
    last_result: { from: "0.7.4", to: "0.8.0", outcome, at: NOW_S, not_resumed: notResumed },
  });
}

export const APPLIED = resultStatus({ type: "applied" });
export const APPLIED_PARTIAL = resultStatus({ type: "applied" }, ["agent-b", "agent-c"]);
export const ROLLED_BACK = resultStatus({
  type: "rolled_back",
  reason: "migration 0042_task_checkpoints failed: column already exists.",
});
export const FAILED = resultStatus({
  type: "failed",
  reason: "The download did not match its checksum.",
});
export const CANNOT_INSTALL = sampleStatus({
  can_install: false,
  cannot_install: "read_only",
  cannot_install_reason:
    "The folder of this install is read-only. Update with your package manager or re-run the install script.",
});

export const SAMPLE_NOW_MS = (NOW_S - 60) * 1000;
