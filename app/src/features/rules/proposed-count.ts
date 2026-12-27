import { cleanup, effect, signal, untracked } from "nsh";
import { listRules, onRulesChanged, type DaemonClient } from "../../api";
import type { ProjectId } from "../../generated";

/**
 * Live count of proposed rules for the sidebar badge: loads once, reloads on `rules_changed`.
 * Null until the first answer (or after a failed load), so the badge stays hidden.
 */
export function createProposedRuleCount(
  client: () => DaemonClient,
  project: () => ProjectId,
) {
  const count = signal<number | null>(null);
  let alive = true;

  async function load(): Promise<void> {
    try {
      const rules = await listRules(untracked(client), { projectId: project(), statuses: ["proposed"] });
      if (alive) {
        count.set(rules.length);
      }
    } catch {
      if (alive) {
        count.set(null);
      }
    }
  }

  // Follows the client: a replaced one is subscribed and asked again.
  effect(() => {
    const stop = onRulesChanged(client(), (changed) => {
      if (changed === untracked(project)) {
        void load();
      }
    });
    queueMicrotask(() => void load());
    cleanup(stop);
  });
  cleanup(() => {
    alive = false;
  });
  return () => count();
}
