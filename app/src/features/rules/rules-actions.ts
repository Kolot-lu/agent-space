import { signal, type Signal } from "nsh";
import {
  approveRule,
  confirmRule,
  errorMessage,
  rejectRule,
  retireRule,
  type DaemonClient,
} from "../../api";
import type { MemoryRecordId, ProjectId, RulePairIssue } from "../../generated";

export type ReasonKind = "reject" | "retire";

export type RulesActionHost = {
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
  readonly alive: () => boolean;
  readonly refresh: () => Promise<void>;
  readonly selectedId: Signal<MemoryRecordId | null>;
  readonly select: (id: MemoryRecordId | null) => void;
};

/** Approve, reject, retire, confirm and keep-one-of-a-pair. */
export function createRulesActions(host: RulesActionHost) {
  const actionError = signal<string | null>(null);
  const acting = signal(false);
  const reasonOpen = signal(false);
  const reasonKind = signal<ReasonKind>("retire");
  const reasonRuleId = signal<MemoryRecordId | null>(null);
  const reasonText = signal("");

  async function runAction(work: () => Promise<void>): Promise<void> {
    acting.set(true);
    actionError.set(null);
    try {
      await work();
      await host.refresh();
    } catch (caught) {
      if (host.alive()) {
        actionError.set(errorMessage(caught));
      }
    } finally {
      if (host.alive()) {
        acting.set(false);
      }
    }
  }

  function session(): { client: DaemonClient; projectId: ProjectId } | null {
    const client = host.getClient();
    const projectId = host.getProjectId();
    if (client == null || projectId == null) {
      return null;
    }
    return { client, projectId };
  }

  async function approve(id: MemoryRecordId): Promise<void> {
    const ready = session();
    if (ready == null) {
      return;
    }
    await runAction(async () => {
      await approveRule(ready.client, {
        projectId: ready.projectId,
        ruleId: id,
      });
    });
  }

  function askReason(kind: ReasonKind, id: MemoryRecordId): void {
    reasonKind.set(kind);
    reasonRuleId.set(id);
    reasonText.set("");
    reasonOpen.set(true);
  }

  async function submitReason(): Promise<void> {
    const ready = session();
    const id = reasonRuleId();
    if (ready == null || id == null) {
      return;
    }
    const reason = reasonText().trim();
    const extra = reason !== "" ? { reason } : {};
    await runAction(async () => {
      const args = { projectId: ready.projectId, ruleId: id, ...extra };
      if (reasonKind() === "reject") {
        await rejectRule(ready.client, args);
      } else {
        await retireRule(ready.client, args);
      }
      reasonOpen.set(false);
      if (host.selectedId() === id) {
        host.select(null);
      }
    });
  }

  async function keepPair(pair: RulePairIssue, keep: "a" | "b"): Promise<void> {
    const ready = session();
    if (ready == null) {
      return;
    }
    const retireId = keep === "a" ? pair.b.record_id : pair.a.record_id;
    await runAction(async () => {
      await retireRule(ready.client, {
        projectId: ready.projectId,
        ruleId: retireId,
      });
    });
  }

  async function confirm(id: MemoryRecordId): Promise<void> {
    const ready = session();
    if (ready == null) {
      return;
    }
    await runAction(async () => {
      await confirmRule(ready.client, ready.projectId, id);
    });
  }

  return {
    actionError,
    acting,
    reasonOpen,
    reasonKind,
    reasonText,
    approve,
    askReason,
    closeReason: () => reasonOpen.set(false),
    submitReason,
    keepPair,
    confirm,
  };
}
