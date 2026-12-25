import type {
  RuleBatch,
  MemoryRecordId,
  ProjectId,
  RecordStatus,
  RecordVersion,
  RuleCheck,
  RuleInput,
  RuleIssue,
  RulePairIssue,
  RuleScope,
  RuleView,
  StaleRule,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type {
  RuleCheck,
  RuleInput,
  RuleIssue,
  RulePairIssue,
  RuleScope,
  RuleView,
  StaleRule,
};

/** Listed rule plus history from `get_rule`. */
export type RuleInspect = {
  readonly rule: RuleView;
  readonly history: readonly RecordVersion[];
};

/**
 * Lists project rules (`list_rules`). Empty `statuses` means Active only.
 */
export async function listRules(
  client: DaemonClient,
  params: {
    readonly projectId: ProjectId;
    readonly statuses?: readonly RecordStatus[];
    readonly tag?: string;
    readonly scope?: RuleScope;
  },
): Promise<RuleView[]> {
  const outcome = await client.request({
    type: "list_rules",
    project_id: params.projectId,
    statuses: params.statuses != null ? [...params.statuses] : [],
    ...(params.tag != null ? { tag: params.tag } : {}),
    ...(params.scope != null ? { scope: params.scope } : {}),
  });
  return expectOutput(outcome, "rules", "list_rules").rules;
}

/** Loads one rule and its supersede history (`get_rule`). */
export async function getRule(
  client: DaemonClient,
  projectId: ProjectId,
  ruleId: MemoryRecordId,
): Promise<RuleInspect> {
  const outcome = await client.request({
    type: "get_rule",
    project_id: projectId,
    rule_id: ruleId,
  });
  const output = expectOutput(outcome, "rule", "get_rule");
  return { rule: output.rule, history: output.history };
}

/** Adds an Active rule as the user (`add_rule`). */
export async function addRule(
  client: DaemonClient,
  projectId: ProjectId,
  input: RuleInput,
): Promise<RuleView> {
  const outcome = await client.request({
    type: "add_rule",
    project_id: projectId,
    input,
  });
  return expectOutput(outcome, "rule", "add_rule").rule;
}

/** Activates a proposed rule (`approve_rule`). */
export async function approveRule(
  client: DaemonClient,
  params: {
    readonly projectId: ProjectId;
    readonly ruleId: MemoryRecordId;
    readonly edit?: RuleInput;
  },
): Promise<RuleView> {
  const outcome = await client.request({
    type: "approve_rule",
    project_id: params.projectId,
    rule_id: params.ruleId,
    ...(params.edit != null ? { edit: params.edit } : {}),
  });
  return expectOutput(outcome, "rule", "approve_rule").rule;
}

type RuleDoneParams = {
  readonly projectId: ProjectId;
  readonly ruleId: MemoryRecordId;
  readonly reason?: string;
};

async function sendRuleDone(
  client: DaemonClient,
  type: "reject_rule" | "retire_rule",
  params: RuleDoneParams,
): Promise<void> {
  const outcome = await client.request({
    type,
    project_id: params.projectId,
    rule_id: params.ruleId,
    ...(params.reason != null ? { reason: params.reason } : {}),
  });
  expectOutput(outcome, "done", type);
}

/** Rejects a proposed rule (`reject_rule`). */
export async function rejectRule(
  client: DaemonClient,
  params: RuleDoneParams,
): Promise<void> {
  await sendRuleDone(client, "reject_rule", params);
}

/** Puts a retired rule back to Proposed (`restore_rule`). */
export async function restoreRule(
  client: DaemonClient,
  projectId: ProjectId,
  ruleId: MemoryRecordId,
): Promise<RuleView> {
  const outcome = await client.request({
    type: "restore_rule",
    project_id: projectId,
    rule_id: ruleId,
  });
  return expectOutput(outcome, "rule", "restore_rule").rule;
}

/** Supersedes an Active rule (`edit_rule`). */
export async function editRule(
  client: DaemonClient,
  projectId: ProjectId,
  ruleId: MemoryRecordId,
  input: RuleInput,
): Promise<RuleView> {
  const outcome = await client.request({
    type: "edit_rule",
    project_id: projectId,
    rule_id: ruleId,
    input,
  });
  return expectOutput(outcome, "rule", "edit_rule").rule;
}

/** Retires an Active or Proposed rule (`retire_rule`). */
export async function retireRule(
  client: DaemonClient,
  params: RuleDoneParams,
): Promise<void> {
  await sendRuleDone(client, "retire_rule", params);
}

/** Replaces the checks that enforce a rule (`set_rule_checks`). */
export async function setRuleChecks(
  client: DaemonClient,
  projectId: ProjectId,
  ruleId: MemoryRecordId,
  checks: readonly RuleCheck[],
): Promise<RuleView> {
  const outcome = await client.request({
    type: "set_rule_checks",
    project_id: projectId,
    rule_id: ruleId,
    checks: [...checks],
  });
  return expectOutput(outcome, "rule", "set_rule_checks").rule;
}

/** Records that the user confirmed a rule (`confirm_rule`). */
export async function confirmRule(
  client: DaemonClient,
  projectId: ProjectId,
  ruleId: MemoryRecordId,
): Promise<void> {
  const outcome = await client.request({
    type: "confirm_rule",
    project_id: projectId,
    rule_id: ruleId,
  });
  expectOutput(outcome, "done", "confirm_rule");
}

/** Lists stale Active rules (`list_stale_rules`). */
export async function listStaleRules(
  client: DaemonClient,
  projectId: ProjectId,
): Promise<StaleRule[]> {
  const outcome = await client.request({
    type: "list_stale_rules",
    project_id: projectId,
  });
  return expectOutput(outcome, "stale_rules", "list_stale_rules").rules;
}

/** Lists duplicate and conflict pairs among Active rules (`list_rule_conflicts`). */
export async function listRuleConflicts(
  client: DaemonClient,
  projectId: ProjectId,
): Promise<RulePairIssue[]> {
  const outcome = await client.request({
    type: "list_rule_conflicts",
    project_id: projectId,
  });
  return expectOutput(outcome, "rule_conflicts", "list_rule_conflicts").pairs;
}

/** Checks a draft rule against existing rules (`check_rule`). */
export async function checkRule(
  client: DaemonClient,
  params: {
    readonly projectId: ProjectId;
    readonly input: RuleInput;
    readonly exclude?: MemoryRecordId;
  },
): Promise<RuleIssue[]> {
  const outcome = await client.request({
    type: "check_rule",
    project_id: params.projectId,
    input: params.input,
    ...(params.exclude != null ? { exclude: params.exclude } : {}),
  });
  return expectOutput(outcome, "rule_issues", "check_rule").issues;
}

export type RulesChangedHandler = (project: ProjectId) => void;

/**
 * Subscribes to `rules_changed`. Returns an unsubscribe function.
 */
export function onRulesChanged(
  client: DaemonClient,
  handler: RulesChangedHandler,
): () => void {
  const listen = client.subscribe;
  if (listen === undefined) {
    return function stopRulesWatch(): void {};
  }
  return listen((event) => {
    switch (event.type) {
      case "rules_changed":
        handler(event.project_id);
        break;
      default:
        break;
    }
  });
}

/** Newest coordinator review batch with something left to undo, or null (`get_last_rule_batch`). */
export async function getLastRuleBatch(
  client: DaemonClient,
  projectId: ProjectId,
): Promise<RuleBatch | null> {
  const outcome = await client.request({
    type: "get_last_rule_batch",
    project_id: projectId,
  });
  return expectOutput(outcome, "last_rule_batch", "get_last_rule_batch").batch;
}

/** Puts back every rule of a coordinator batch nobody changed since (`undo_rule_batch`). */
export async function undoRuleBatch(
  client: DaemonClient,
  projectId: ProjectId,
  batchId: string,
): Promise<{ readonly restored: number; readonly skipped: number }> {
  const outcome = await client.request({
    type: "undo_rule_batch",
    project_id: projectId,
    batch_id: batchId,
  });
  const output = expectOutput(outcome, "rule_batch_undone", "undo_rule_batch");
  return { restored: output.restored, skipped: output.skipped };
}
