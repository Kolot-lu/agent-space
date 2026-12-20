import { signal } from "nsh";
import {
  errorMessage,
  setRuleChecks,
  type DaemonClient,
} from "../../api";
import type {
  CheckKind,
  MemoryRecordId,
  ProjectId,
  RuleCheck,
  RuleView,
} from "../../generated";
import { MAX_RULE_CHECKS } from "./rules-check-copy";

export type CheckDraft = {
  readonly id: string;
  readonly kind: CheckKind;
  readonly reference: string;
};

export type RulesChecksHost = {
  readonly alive: () => boolean;
  readonly refresh: () => Promise<void>;
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
};

let nextDraftId = 1;

function draftId(): string {
  const id = `check-${nextDraftId}`;
  nextDraftId += 1;
  return id;
}

/** One empty Git hook row, used when turning advice into a check. */
export function emptyCheckDraft(): CheckDraft {
  return { id: draftId(), kind: "git_hook", reference: "" };
}

/** Sheet rows from the rule's current checks, or one empty row. */
export function draftsFromChecks(checks: readonly RuleCheck[]): CheckDraft[] {
  if (checks.length === 0) {
    return [emptyCheckDraft()];
  }
  return checks.map((check) => ({
    id: draftId(),
    kind: check.kind,
    reference: check.reference,
  }));
}

/** Payload sent to `set_rule_checks`. */
export function checksFromDrafts(drafts: readonly CheckDraft[]): RuleCheck[] {
  return drafts.map((draft) => ({
    kind: draft.kind,
    reference:
      draft.kind === "daemon" ? draft.reference : draft.reference.trim(),
  }));
}

function withKind(draft: CheckDraft, kind: CheckKind): CheckDraft {
  if (kind === draft.kind) {
    return draft;
  }
  if (kind === "daemon") {
    return { ...draft, kind, reference: "owned_paths_only" };
  }
  return { ...draft, kind, reference: "" };
}

/** Edit-checks sheet: rows, save, daemon validation kept inline. */
export function createRulesChecks(host: RulesChecksHost) {
  const checksOpen = signal(false);
  const checksRuleId = signal<MemoryRecordId | null>(null);
  const checkDrafts = signal<readonly CheckDraft[]>([]);
  const checksError = signal<string | null>(null);
  const checksBusy = signal(false);

  function openChecks(rule: RuleView): void {
    checksRuleId.set(rule.record_id);
    checkDrafts.set(draftsFromChecks(rule.enforced_by));
    checksError.set(null);
    checksOpen.set(true);
  }

  function closeChecks(): void {
    checksOpen.set(false);
  }

  function patchCheckDraft(id: string, patch: Partial<CheckDraft>): void {
    checkDrafts.set(
      checkDrafts().map((draft) =>
        draft.id === id ? { ...draft, ...patch } : draft,
      ),
    );
  }

  function setCheckDraftKind(id: string, kind: CheckKind): void {
    checkDrafts.set(
      checkDrafts().map((draft) =>
        draft.id === id ? withKind(draft, kind) : draft,
      ),
    );
  }

  function addCheckRow(): void {
    if (checkDrafts().length >= MAX_RULE_CHECKS) {
      return;
    }
    checkDrafts.set([...checkDrafts(), emptyCheckDraft()]);
  }

  function removeCheckRow(id: string): void {
    const next = checkDrafts().filter((draft) => draft.id !== id);
    checkDrafts.set(next.length === 0 ? [emptyCheckDraft()] : next);
  }

  async function submitChecks(): Promise<void> {
    const client = host.getClient();
    const projectId = host.getProjectId();
    const id = checksRuleId();
    if (client == null || projectId == null || id == null) {
      return;
    }
    checksBusy.set(true);
    checksError.set(null);
    try {
      await setRuleChecks(
        client,
        projectId,
        id,
        checksFromDrafts(checkDrafts()),
      );
      closeChecks();
      await host.refresh();
    } catch (caught) {
      if (host.alive()) {
        checksError.set(errorMessage(caught));
      }
    } finally {
      if (host.alive()) {
        checksBusy.set(false);
      }
    }
  }

  return {
    checksOpen,
    checksRuleId,
    checkDrafts,
    checksError,
    checksBusy,
    openChecks,
    closeChecks,
    patchCheckDraft,
    setCheckDraftKind,
    addCheckRow,
    removeCheckRow,
    submitChecks,
  };
}
