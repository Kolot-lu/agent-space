import type { EnsureDaemonResult } from "../../api";

/**
 * UI state for an outdated daemon while agents may still be working.
 */
export type OutdatedDaemonPhase =
  | { readonly kind: "up_to_date" }
  | { readonly kind: "outdated_waiting" }
  | { readonly kind: "restarting" }
  | { readonly kind: "failed"; readonly message: string };

/** Maps `ensureDaemon` outcome onto the banner state machine. */
export function phaseFromEnsureResult(
  result: EnsureDaemonResult,
): OutdatedDaemonPhase {
  if (result.kind === "outdated_busy") {
    return { kind: "outdated_waiting" };
  }
  return { kind: "up_to_date" };
}

/** True while the banner should stay visible. */
export function showsOutdatedBanner(phase: OutdatedDaemonPhase): boolean {
  return phase.kind !== "up_to_date";
}

/** Enter the in-flight restart phase. */
export function beginRestartPhase(): OutdatedDaemonPhase {
  return { kind: "restarting" };
}

/** Leave the outdated flow after a successful restart. */
export function restartSucceededPhase(): OutdatedDaemonPhase {
  return { kind: "up_to_date" };
}

/** Keep the banner and surface an inline error. */
export function restartFailedPhase(message: string): OutdatedDaemonPhase {
  return { kind: "failed", message };
}
