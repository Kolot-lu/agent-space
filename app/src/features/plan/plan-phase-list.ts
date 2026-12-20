import type { PhaseView } from "../../generated";

/**
 * Ordered phases from an overview. The mind-map filter and the Phases tab
 * both read this list so labels stay in one place.
 */
export function orderedPlanPhases(
  phases: readonly PhaseView[],
): PhaseView[] {
  return phases
    .slice()
    .sort(
      (left, right) =>
        left.phase.number - right.phase.number ||
        left.phase.id.localeCompare(right.phase.id),
    );
}

/** Toolbar and row title: `2 · Orders & payments`. */
export function planPhaseLabel(view: PhaseView): string {
  return `${view.phase.number} · ${view.phase.name}`;
}

/** Exit criteria as one line for the phase row. */
export function planPhaseExitText(view: PhaseView): string {
  return view.phase.exit_criteria
    .map((item) => item.trim())
    .filter((item) => item !== "")
    .join("; ");
}
