import { resource } from "nsh";

/**
 * Runs `load` whenever `source` gives a new value, and not while it gives `null`,
 * `undefined` or `false`. The load starts outside the reactive run, so it may write
 * signals at once (a loading flag) without writing from an effect. Errors are the
 * load's own business: it reports them through its own state.
 */
export function loadWhen<S>(
  source: () => S | null | undefined | false,
  load: (value: S) => unknown,
): void {
  resource(source, async (value) => {
    await load(value);
  });
}
