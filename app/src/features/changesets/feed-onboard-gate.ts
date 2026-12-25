import { resource } from "nsh";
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
  const none = resource(
    () => (options.empty() ? { client: options.client(), project: options.project() } : null),
    ({ client, project }) =>
      listChangesets(client, project, false, 1).then(
        (rows) => rows.length === 0,
        () => false,
      ),
  );
  return () => options.empty() && none() === true;
}
