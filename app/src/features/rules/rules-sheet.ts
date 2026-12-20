import { signal } from "nsh";
import {
  addRule,
  approveRule,
  checkRule,
  editRule,
  errorMessage,
  type DaemonClient,
  type RuleIssue,
} from "../../api";
import type { MemoryRecordId, ProjectId, RuleView } from "../../generated";
import {
  draftFromRule,
  draftReadyToCheck,
  emptyRuleDraft,
  inputFromDraft,
  type RuleDraft,
} from "./rule-form";
import { RULE_CHECK_DEBOUNCE_MS } from "./rules-copy";

export type RuleSheetMode = "add" | "edit" | "approve";

export type RulesSheetHost = {
  readonly alive: () => boolean;
  readonly refresh: () => Promise<void>;
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
};

/** Add / edit / approve-with-edit sheet, with a debounced CheckRule. */
export function createRulesSheet(host: RulesSheetHost) {
  const sheetOpen = signal(false);
  const sheetMode = signal<RuleSheetMode>("add");
  const sheetRuleId = signal<MemoryRecordId | null>(null);
  const draft = signal<RuleDraft>(emptyRuleDraft());
  const issues = signal<readonly RuleIssue[]>([]);
  const submitError = signal<string | null>(null);
  const sheetBusy = signal(false);
  let checkTimer: ReturnType<typeof setTimeout> | null = null;
  let checkGen = 0;

  function openAdd(): void {
    sheetMode.set("add");
    sheetRuleId.set(null);
    draft.set(emptyRuleDraft());
    issues.set([]);
    submitError.set(null);
    sheetOpen.set(true);
  }

  function openEdit(rule: RuleView, mode: RuleSheetMode): void {
    sheetMode.set(mode);
    sheetRuleId.set(rule.record_id);
    draft.set(draftFromRule(rule));
    issues.set([]);
    submitError.set(null);
    sheetOpen.set(true);
    scheduleCheck();
  }

  function closeSheet(): void {
    sheetOpen.set(false);
    stopTimer();
  }

  function patchDraft(patch: Partial<RuleDraft>): void {
    draft.set({ ...draft(), ...patch });
    scheduleCheck();
  }

  function scheduleCheck(): void {
    stopTimer();
    checkTimer = setTimeout(() => {
      checkTimer = null;
      void runCheck();
    }, RULE_CHECK_DEBOUNCE_MS);
  }

  async function runCheck(): Promise<void> {
    const client = host.getClient();
    const projectId = host.getProjectId();
    if (client == null || projectId == null || !sheetOpen()) {
      return;
    }
    if (!draftReadyToCheck(draft())) {
      issues.set([]);
      return;
    }
    const gen = (checkGen += 1);
    try {
      const id = sheetRuleId();
      const exclude = sheetMode() === "add" || id == null ? undefined : id;
      const next = await checkRule(client, {
        projectId,
        input: inputFromDraft(draft()),
        exclude,
      });
      if (host.alive() && gen === checkGen) {
        issues.set(next);
      }
    } catch (caught) {
      if (host.alive() && gen === checkGen) {
        submitError.set(errorMessage(caught));
      }
    }
  }

  async function submitSheet(): Promise<void> {
    const client = host.getClient();
    const projectId = host.getProjectId();
    if (client == null || projectId == null) {
      return;
    }
    sheetBusy.set(true);
    submitError.set(null);
    const input = inputFromDraft(draft());
    const id = sheetRuleId();
    try {
      if (sheetMode() === "add") {
        await addRule(client, projectId, input);
      } else if (sheetMode() === "approve" && id != null) {
        await approveRule(client, { projectId, ruleId: id, edit: input });
      } else if (id != null) {
        await editRule(client, projectId, id, input);
      }
      closeSheet();
      await host.refresh();
    } catch (caught) {
      if (host.alive()) {
        submitError.set(errorMessage(caught));
      }
    } finally {
      if (host.alive()) {
        sheetBusy.set(false);
      }
    }
  }

  function stopTimer(): void {
    if (checkTimer != null) {
      clearTimeout(checkTimer);
      checkTimer = null;
    }
  }

  return {
    sheetOpen,
    sheetMode,
    sheetRuleId,
    draft,
    issues,
    submitError,
    sheetBusy,
    openAdd,
    openEdit,
    closeSheet,
    patchDraft,
    submitSheet,
    stopTimer,
  };
}
