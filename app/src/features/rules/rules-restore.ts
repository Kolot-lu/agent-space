import { signal } from "nsh";
import { errorMessage, restoreRule } from "../../api";
import type { RuleView } from "../../generated";
import { rulesSession, type RulesDaemonHost } from "./rules-host";

/** Retired rules shown under the proposals before "Show all". */
export const RETIRED_VISIBLE = 20;

export type RulesRestoreHost = RulesDaemonHost & {
  readonly alive: () => boolean;
  readonly refresh: () => Promise<void>;
};

/** Newest first, so a rule rejected a moment ago is at the top. */
export function retiredNewestFirst(rules: readonly RuleView[]): RuleView[] {
  return [...rules].sort((left, right) => right.updated_at - left.updated_at);
}

/** "Rejected" section state: open/closed, show all, and Restore (back to Proposed). */
export function createRulesRestore(host: RulesRestoreHost) {
  const open = signal(false);
  const showAll = signal(false);
  const restoring = signal<string | null>(null);
  const error = signal<string | null>(null);

  async function restore(ruleId: string): Promise<void> {
    const ready = rulesSession(host);
    if (ready == null || restoring() != null) {
      return;
    }
    restoring.set(ruleId);
    error.set(null);
    try {
      await restoreRule(ready.client, ready.projectId, ruleId);
    } catch (caught) {
      if (host.alive()) {
        error.set(`Could not restore the rule: ${errorMessage(caught)}`);
      }
    } finally {
      if (host.alive()) {
        restoring.set(null);
        await host.refresh();
      }
    }
  }

  return {
    open,
    showAll,
    restoring,
    error,
    toggle: () => open.set(!open()),
    showEverything: () => showAll.set(true),
    restore,
  };
}

export type RulesRestore = ReturnType<typeof createRulesRestore>;
