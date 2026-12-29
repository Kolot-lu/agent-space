import type { AutonomyMode, AutonomyStopReason } from "../../generated";
import { formatTokenCount } from "../workspace/token-format";

const MODE_LABEL: Record<AutonomyMode, string> = {
  manual: "Manual",
  semi: "Semi",
  auto: "Auto",
};

const MODE_DESCRIPTION: Record<AutonomyMode, string> = {
  manual: "Proposes the next task; you approve each start.",
  semi: "Continues within the current phase; asks at phase end.",
  auto: "Runs until the goal or a stop condition.",
};

export const AUTONOMY_MODES: readonly AutonomyMode[] = ["manual", "semi", "auto"];

export function autonomyModeLabel(mode: AutonomyMode): string {
  return MODE_LABEL[mode];
}

export function autonomyModeDescription(mode: AutonomyMode): string {
  return MODE_DESCRIPTION[mode];
}

/**
 * One-line autonomy stop reason for the banner and system feed lines.
 */
export function stopReasonText(reason: AutonomyStopReason): string {
  if (reason.kind === "budget_tokens") {
    return `used ${formatTokenCount(reason.used)} of ${formatTokenCount(reason.limit)} tokens`;
  }
  if (reason.kind === "budget_time") {
    return `used ${reason.minutes} minutes`;
  }
  if (reason.kind === "repeated_failures") {
    return `task failed ${reason.count} times`;
  }
  if (reason.kind === "unanswerable_permission") {
    return "permission";
  }
  if (reason.kind === "phase_finished") {
    return "phase finished";
  }
  if (reason.kind === "plan_finished") {
    return "plan finished";
  }
  return "paused by you";
}

/**
 * Running status: tokens and minutes used in the current run.
 */
export function runningStatusText(tokensUsed: number, minutesUsed: number): string {
  return `Running · ${formatTokenCount(tokensUsed)} tokens · ${minutesUsed} min used`;
}

/** What Pause does, next to its button: the coordinator stops, the other agents do not. */
export const PAUSE_AUTONOMY_NOTE =
  "Pause keeps the coordinator from starting new work or changing tasks until you press Resume. Agents already working carry on.";
