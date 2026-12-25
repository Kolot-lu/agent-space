import { signal } from "nsh";
import { errorMessage, undoRuleBatch } from "../../api";
import type { RuleBatch } from "../../generated";
import { formatRelativeTime } from "../memory";
import { rulesSession, type RulesDaemonHost } from "./rules-host";

export type RulesBatchHost = RulesDaemonHost & {
  readonly alive: () => boolean;
  readonly refresh: () => Promise<void>;
  readonly batch: () => RuleBatch | null;
};

/** "Last coordinator batch: approved 2, rejected 140 · 4 min ago". */
export function batchLine(batch: RuleBatch, nowMs: number): string {
  const parts = [
    batch.approved > 0 ? `approved ${batch.approved}` : null,
    batch.rejected > 0 ? `rejected ${batch.rejected}` : null,
  ].filter((part) => part != null);
  return `Last coordinator batch: ${parts.join(", ")} · ${formatRelativeTime(batch.at_ms, nowMs)}`;
}

/** Result copy after an undo. */
export function undoneLine(restored: number, skipped: number): string {
  const base = `Restored ${restored} ${restored === 1 ? "rule" : "rules"} to Proposed`;
  return skipped > 0 ? `${base}; ${skipped} changed since and left alone.` : `${base}.`;
}

/** Undo of the newest coordinator batch from the Rules screen. */
export function createRulesBatch(host: RulesBatchHost) {
  const undoing = signal(false);
  const error = signal<string | null>(null);
  const notice = signal<string | null>(null);

  async function undo(): Promise<void> {
    const ready = rulesSession(host);
    const batch = host.batch();
    if (ready == null || batch == null || undoing()) {
      return;
    }
    undoing.set(true);
    error.set(null);
    notice.set(null);
    try {
      const done = await undoRuleBatch(ready.client, ready.projectId, batch.batch_id);
      if (host.alive()) {
        notice.set(undoneLine(done.restored, done.skipped));
      }
    } catch (caught) {
      if (host.alive()) {
        error.set(`Could not undo the batch: ${errorMessage(caught)}`);
      }
    } finally {
      if (host.alive()) {
        undoing.set(false);
        await host.refresh();
      }
    }
  }

  return { undoing, error, notice, undo, dismissNotice: () => notice.set(null) };
}

export type RulesBatch = ReturnType<typeof createRulesBatch>;
