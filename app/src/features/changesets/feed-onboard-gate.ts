import { cleanup, effect, signal, untracked } from "nsh";
import { listChangesets, type DaemonClient } from "../../api";
import type { ProjectId } from "../../generated";

/**
 * True when the empty feed should offer onboarding (no changesets yet).
 * A failed list hides the action so older harnesses keep their empty state.
 */
export function bindFeedOnboardOffer(options: {
  readonly client: () => DaemonClient;
  readonly project: () => ProjectId;
  readonly empty: () => boolean;
}): () => boolean {
  const offer = signal(false);
  effect(() => {
    const empty = options.empty();
    const client = options.client();
    const project = options.project();
    if (!empty) {
      offer.set(false);
      return;
    }
    let alive = true;
    void listChangesets(client, project, false, 1)
      .then((rows) => {
        if (alive) {
          offer.set(rows.length === 0);
        }
      })
      .catch(() => {
        if (alive) {
          offer.set(false);
        }
      });
    cleanup(() => {
      alive = false;
    });
  });
  return () => untracked(() => offer()) && options.empty();
}
