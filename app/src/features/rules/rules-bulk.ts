import { signal } from "nsh";
import { approveRule, errorMessage, rejectRule, sendToCoordinator } from "../../api";
import type { Agent, RuleView } from "../../generated";
import { rulesSession, type RulesDaemonHost } from "./rules-host";

/** Proposals listed by id and title in the triage prompt; above this the coordinator lists them. */
export const TRIAGE_INLINE_LIMIT = 20;

export type RulesBulkHost = RulesDaemonHost & {
  readonly alive: () => boolean;
  readonly refresh: () => Promise<void>;
  readonly proposed: () => readonly RuleView[];
  readonly agents: () => readonly Agent[];
};

/** True when the project has a coordinator that is not stopped or failed. */
export function hasLiveCoordinator(agents: readonly Agent[]): boolean {
  return agents.some(
    (agent) =>
      agent.kind === "coordinator" &&
      agent.status.type !== "stopped" &&
      agent.status.type !== "failed",
  );
}

/**
 * Short triage request: ids and titles, or a pointer to the `list_rule_proposals` summary when there
 * are many. The coordinator decides with `review_rule_proposals` (selectors for groups, ids for
 * exceptions); the user can undo the batch.
 */
export function triagePrompt(proposed: readonly RuleView[]): string {
  const head =
    `Please triage the ${proposed.length} proposed rules of this project: approve the correct ones, ` +
    "reject duplicates, wrong scope, outdated text and fragments, each with a one-line reason. " +
    "Decide groups at once with review_rule_proposals selectors (source, tag, scope) and use ids " +
    "only for exceptions. Your decisions apply right away and show in the Feed; I can undo the batch in Rules.";
  if (proposed.length > TRIAGE_INLINE_LIMIT) {
    return `${head}\nThere are too many to list here: read the list_rule_proposals summary first.`;
  }
  const lines = proposed.map((rule) => `- ${rule.record_id}: ${rule.title}`);
  return `${head}\n${lines.join("\n")}`;
}

/** Which bulk action runs or waits for confirmation. */
export type BulkKind = "approve" | "reject";

/** Progress and error copy for a bulk action. */
export function bulkCopy(kind: BulkKind): { readonly running: string; readonly done: string } {
  return kind === "approve"
    ? { running: "Approving", done: "Approved" }
    : { running: "Rejecting", done: "Rejected" };
}

/**
 * "Approve all" / "Reject all" (sequential, stop on the first error) and coordinator triage.
 */
export function createRulesBulk(host: RulesBulkHost) {
  const confirmKind = signal<BulkKind | null>(null);
  const bulkKind = signal<BulkKind>("approve");
  const bulkRunning = signal(false);
  const bulkDone = signal(0);
  const bulkTotal = signal(0);
  const bulkError = signal<string | null>(null);
  const triageOpen = signal(false);
  const triageSending = signal(false);
  const triageSent = signal(false);
  const triageError = signal<string | null>(null);

  async function runAll(kind: BulkKind): Promise<void> {
    const ready = rulesSession(host);
    const ids = host.proposed().map((rule) => rule.record_id);
    if (ready == null || ids.length === 0) {
      return;
    }
    confirmKind.set(null);
    bulkKind.set(kind);
    bulkRunning.set(true);
    bulkError.set(null);
    bulkDone.set(0);
    bulkTotal.set(ids.length);
    try {
      for (const ruleId of ids) {
        const params = { projectId: ready.projectId, ruleId };
        await (kind === "approve" ? approveRule(ready.client, params) : rejectRule(ready.client, params));
        bulkDone.set(bulkDone() + 1);
      }
    } catch (caught) {
      if (host.alive()) {
        bulkError.set(`${bulkCopy(kind).done} ${bulkDone()} of ${ids.length}: ${errorMessage(caught)}`);
      }
    } finally {
      if (host.alive()) {
        bulkRunning.set(false);
        await host.refresh();
      }
    }
  }

  async function sendTriage(): Promise<void> {
    const ready = rulesSession(host);
    if (ready == null || host.proposed().length === 0) {
      return;
    }
    triageSending.set(true);
    triageError.set(null);
    try {
      await sendToCoordinator(ready.client, ready.projectId, triagePrompt(host.proposed()));
      if (host.alive()) {
        triageSent.set(true);
      }
    } catch (caught) {
      if (host.alive()) {
        triageError.set(errorMessage(caught));
      }
    } finally {
      if (host.alive()) {
        triageSending.set(false);
      }
    }
  }

  function openTriage(): void {
    triageSent.set(false);
    triageError.set(null);
    triageOpen.set(true);
  }

  return {
    confirmKind,
    bulkKind,
    bulkRunning,
    bulkDone,
    bulkTotal,
    bulkError,
    openConfirm: (kind: BulkKind) => confirmKind.set(kind),
    closeConfirm: () => confirmKind.set(null),
    approveAll: () => runAll("approve"),
    rejectAll: () => runAll("reject"),
    runConfirmed: () => {
      const kind = confirmKind();
      return kind == null ? Promise.resolve() : runAll(kind);
    },
    triageOpen,
    triageSending,
    triageSent,
    triageError,
    coordinatorRunning: () => hasLiveCoordinator(host.agents()),
    openTriage,
    closeTriage: () => triageOpen.set(false),
    sendTriage,
  };
}

export type RulesBulk = ReturnType<typeof createRulesBulk>;
