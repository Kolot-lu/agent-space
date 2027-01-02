import { errorMessage, type DaemonClient } from "../api";

/**
 * Refreshes a session from the daemon so only the newest request wins: an older answer that
 * arrives late, or one that arrives after `cancel`, is dropped without touching the session.
 */
export function createLatestRefresh(
  binding: { readonly client: () => DaemonClient | null },
  error: { set(message: string | null): void },
) {
  let generation = 0;
  return {
    /** Fetches with the bound client, applies the answer, and clears or sets the error. */
    async run<T>(
      fetch: (client: DaemonClient) => Promise<T>,
      apply: (answer: T) => void,
    ): Promise<void> {
      const client = binding.client();
      if (client == null) {
        return;
      }
      const token = ++generation;
      try {
        const answer = await fetch(client);
        if (token !== generation) {
          return;
        }
        apply(answer);
        error.set(null);
      } catch (err) {
        if (token !== generation) {
          return;
        }
        error.set(errorMessage(err));
      }
    },
    /** Drops every request still in flight. */
    cancel(): void {
      generation += 1;
    },
  };
}
