import { cleanup, computed, effect } from "nsh";
import { watchLink, type DaemonClient } from "../../api";
import type { Event, ProjectId } from "../../generated";
import {
  projectAutonomyStore,
  type ProjectAutonomyStore,
} from "./autonomy-controller";

/**
 * Loads the shared project store and reloads it on `autonomy_changed`.
 * Call from a component body so the effect has an owner.
 */
export function bindProjectAutonomy(options: {
  readonly client: () => DaemonClient | null;
  readonly projectId: () => ProjectId | null;
}): () => ProjectAutonomyStore | null {
  // By value: a saved project must not read the policy again.
  const shownClient = computed(options.client);
  const shownProject = computed(options.projectId);
  const link = watchLink(shownClient);
  effect(() => {
    // Read again once a lost link is back.
    link.returns();
    const client = shownClient();
    const projectId = shownProject();
    if (client == null || projectId == null) {
      return;
    }
    const store = projectAutonomyStore(projectId);
    void store.load(client);
    const unsubscribe = client.subscribe((event: Event) => {
      if (event.type === "autonomy_changed" && event.project === projectId) {
        void store.load(client);
      }
    });
    cleanup(() => unsubscribe());
  });
  return () => {
    const projectId = options.projectId();
    return projectId == null ? null : projectAutonomyStore(projectId);
  };
}
