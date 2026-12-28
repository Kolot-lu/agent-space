import type { MemoryPolicy } from "../../generated";
import { shortSuffix } from "../commands/format";
import type { GuardView } from "./state";

/**
 * Human label for a memory policy in UI copy.
 */
export function policyLabel(policy: MemoryPolicy): string {
  switch (policy) {
    case "warn":
      return "Warn";
    case "ask":
      return "Ask";
    case "auto":
      return "Auto-kill";
    default: {
      const _exhaustive: never = policy;
      return _exhaustive;
    }
  }
}

/**
 * Warn banner body after the bold RAM lead-in.
 */
export function bannerBodyText(view: GuardView): string {
  const queue =
    `New heavy commands will queue until usage drops below ${bannerRearmFloor(view.warnAt)} %.`;
  if (view.heavyRunning <= 0) {
    return queue;
  }
  const noun = view.heavyRunning === 1 ? "command is" : "commands are";
  return `${view.heavyRunning} heavy ${noun} running${shortSuffix(view.lightRunning)}. ${queue}`;
}

/**
 * Bold lead-in for the warn banner.
 */
export function bannerLeadText(ram: number): string {
  return `Memory is at ${ram} %.`;
}

/**
 * Ask dialog title.
 */
export function askTitleText(ram: number): string {
  return `Memory at ${ram} %. Free some now?`;
}

/**
 * Footer line under the killable list (link text is separate).
 */
export function askFooterPrefix(view: GuardView): string {
  return `Policy: ${policyLabel(view.policy)} · thresholds ${view.warnAt} % warn, ${view.actAt} % act · change in `;
}

export const ASK_FOOTER_LINK = "Settings › Resources";

/**
 * Re-arm / queue-drop floor shown in copy (warn − 5).
 */
export function bannerRearmFloor(warnAt: number): number {
  return Math.max(0, warnAt - 5);
}

/**
 * Meta line under a killable row: `project · agent · Class`.
 */
export function killableMetaLine(input: {
  readonly project: string;
  readonly agent: string;
  readonly classLabel: string;
}): string {
  return `${input.project} · ${input.agent} · ${input.classLabel}`;
}
