import { cleanup, signal } from "nsh";
import { listRules, onRulesChanged, type DaemonClient } from "../../api";
import type { ProjectId } from "../../generated";

/**
 * Live count of proposed rules for the sidebar badge: loads once, reloads on `rules_changed`.
 * Null until the first answer (or after a failed load), so the badge stays hidden.
 */
export function createProposedRuleCount(client: DaemonClient, project: () => ProjectId) {
  const count = signal<number | null>(null);
  let alive = true;

  async function load(): Promise<void> {
    try {
      const rules = await listRules(client, { projectId: project(), statuses: ["proposed"] });
      if (alive) {
        count.set(rules.length);
      }
    } catch {
      if (alive) {
        count.set(null);
      }
    }
  }

  const stop = onRulesChanged(client, (changed) => {
    if (changed === project()) {
      void load();
    }
  });
  cleanup(() => {
    alive = false;
    stop();
  });
  void load();
  return () => count();
}
