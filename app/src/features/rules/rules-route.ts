import type { RulesTab } from "./rules-controller";

let requested: RulesTab | null = null;

/** Asks the next Rules screen to open on `tab` (e.g. Proposed from a message). */
export function requestRulesTab(tab: RulesTab): void {
  requested = tab;
}

/** The requested tab, once; later screens open on Active again. */
export function takeRequestedRulesTab(): RulesTab | null {
  const tab = requested;
  requested = null;
  return tab;
}
