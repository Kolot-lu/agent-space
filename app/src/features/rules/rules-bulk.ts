import { signal } from "nsh";
import { approveRule, errorMessage, sendToCoordinator } from "../../api";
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
 * Short triage request: ids and titles, or a pointer to `list_rule_proposals` when there are many.
 * Agents cannot approve or reject rules, so the coordinator recommends and the user decides.
 */
export function triagePrompt(proposed: readonly RuleView[]): string {
  const head =
    `Please triage the ${proposed.length} proposed rules of this project. ` +
    "Decide which are correct and which should be rejected (duplicates, wrong scope, outdated). " +
    "You cannot approve or reject them yourself: answer with one post_status that lists the rules " +
    "to reject, each with its id and a one-line reason. I approve the rest.";
  if (proposed.length > TRIAGE_INLINE_LIMIT) {
    return `${head}\nThere are too many to list here: call list_rule_proposals.`;
  }
  const lines = proposed.map((rule) => `- ${rule.record_id}: ${rule.title}`);
  return `${head}\n${lines.join("\n")}`;
}

/** "Approve all" (sequential, stops on the first error) and "Ask the coordinator to triage". */
export function createRulesBulk(host: RulesBulkHost) {
  const approveAllOpen = signal(false);
  const bulkRunning = signal(false);
  const bulkDone = signal(0);
  const bulkTotal = signal(0);
  const bulkError = signal<string | null>(null);
  const triageOpen = signal(false);
  const triageSending = signal(false);
  const triageSent = signal(false);
  const triageError = signal<string | null>(null);

  async function approveAll(): Promise<void> {
    const ready = rulesSession(host);
    const ids = host.proposed().map((rule) => rule.record_id);
    if (ready == null || ids.length === 0) {
      return;
    }
    approveAllOpen.set(false);
    bulkRunning.set(true);
    bulkError.set(null);
    bulkDone.set(0);
    bulkTotal.set(ids.length);
    try {
      for (const ruleId of ids) {
        await approveRule(ready.client, { projectId: ready.projectId, ruleId });
        bulkDone.set(bulkDone() + 1);
      }
    } catch (caught) {
      if (host.alive()) {
        bulkError.set(`Approved ${bulkDone()} of ${ids.length}: ${errorMessage(caught)}`);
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
    approveAllOpen,
    bulkRunning,
    bulkDone,
    bulkTotal,
    bulkError,
    openApproveAll: () => approveAllOpen.set(true),
    closeApproveAll: () => approveAllOpen.set(false),
    approveAll,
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
