import { signal } from "nsh";

/**
 * What is folded open on the Phases tab. The phase that was current when the plan was first
 * shown starts open; what the user opens or folds afterwards stays.
 */
export function createPlanFolding() {
  const openedOn = signal<string | null>(null);
  const chosen = signal<ReadonlyMap<string, boolean>>(new Map());
  const done = signal<ReadonlySet<string>>(new Set());
  const expanded = (phase: string): boolean => chosen().get(phase) ?? openedOn() === phase;
  return {
    expanded,
    /** Call once, when the current phase is first known. */
    openOn: (phase: string): void => openedOn.set(phase),
    toggle: (phase: string): void => {
      chosen.set(new Map(chosen()).set(phase, !expanded(phase)));
    },
    doneShown: (phase: string): boolean => done().has(phase),
    toggleDone: (phase: string): void => {
      const next = new Set(done());
      if (!next.delete(phase)) {
        next.add(phase);
      }
      done.set(next);
    },
  };
}

export type PlanFolding = ReturnType<typeof createPlanFolding>;
