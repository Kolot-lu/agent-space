import { cleanup, computed, effect, signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { ProjectId } from "../../generated";
import { bindPendingChanges } from "./bind-pending-changes";
import { bindChangesNavigator } from "./review-route";

/**
 * Workspace side of the Changes page: opening a changeset anywhere shows the page, and the
 * sidebar badge counts pending items of the open project.
 */
export function createChangesSection(options: {
  readonly client: () => DaemonClient;
  readonly project: () => ProjectId;
  readonly show: () => void;
}): { readonly pendingCount: () => number } {
  cleanup(bindChangesNavigator({ project: options.project, show: options.show }));
  // Reports carry their project so a switch shows zero until the new count arrives.
  const report = signal<{ readonly project: ProjectId; readonly count: number } | null>(null);
  // By value: a saved project must not count the waiting items again.
  const shownProject = computed(options.project);
  const shownClient = computed(options.client);
  effect(() => {
    const project = shownProject();
    const stop = bindPendingChanges(shownClient(), project, (next) => {
      report.set({ project, count: next.count });
    });
    cleanup(stop);
  });
  const pendingCount = computed(() => {
    const last = report();
    return last != null && last.project === options.project() ? last.count : 0;
  });
  return { pendingCount: () => pendingCount() };
}
