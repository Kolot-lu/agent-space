/**
 * Resolves after the reactive run that is executing now has finished. An effect that starts
 * async work awaits this before its first signal write, so no write happens inside the run.
 */
export function afterReactiveRun(): Promise<void> {
  return Promise.resolve();
}
