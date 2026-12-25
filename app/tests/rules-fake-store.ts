import type {
  ModelSettings,
  RecordStatus,
  RuleBatch,
  RuleCheck,
  RuleImportSource,
  RuleInput,
  RuleIssue,
  RuleView,
} from "../src/generated";
import {
  sampleActiveRules,
  sampleConflicts,
  sampleProposedRules,
  sampleRetiredRule,
  sampleStale,
} from "./rules-sample";

export type RulesFakeState = {
  active: RuleView[];
  proposed: RuleView[];
  retired: RuleView[];
  empty?: boolean;
  importSources?: RuleImportSource[];
  importError?: string;
  /** Approvals that succeed before `approve_rule` starts failing (unset: never fails). */
  approveFailAfter?: number;
  /** Rejections that succeed before `reject_rule` starts failing (unset: never fails). */
  rejectFailAfter?: number;
  /** Coordinator batch the Undo row offers; cleared by `undo_rule_batch`. */
  lastBatch?: RuleBatch | null;
  /** Hide the coordinator from `list_agents`. */
  noCoordinator?: boolean;
};

export const RULES_FAKE_SETTINGS: ModelSettings = {
  global: {
    coordinator: { provider: "claude", model: "opus" },
    worker: { provider: "cursor", model: "gpt-5" },
  },
  roles: [
    { role: "backend", model: { provider: "claude", model: "sonnet" } },
    { role: "frontend", model: { provider: "cursor", model: "gpt-5" } },
  ],
};

export function defaultRulesFakeState(
  empty = false,
  importSources?: RuleImportSource[],
): RulesFakeState {
  if (empty) {
    return { active: [], proposed: [], retired: [], empty: true, importSources };
  }
  return {
    active: sampleActiveRules(),
    proposed: sampleProposedRules(),
    retired: [sampleRetiredRule()],
    importSources,
  };
}

export function listedRules(
  state: RulesFakeState,
  statuses: readonly RecordStatus[],
  tag: string | undefined,
): RuleView[] {
  const wanted = statuses.length === 0 ? (["active"] as RecordStatus[]) : statuses;
  const pool = [
    ...(wanted.includes("active") ? state.active : []),
    ...(wanted.includes("proposed") ? state.proposed : []),
    ...(wanted.includes("retired") ? state.retired : []),
  ];
  if (tag == null || tag === "") {
    return pool;
  }
  return pool.filter((rule) => rule.tags.includes(tag));
}

export function findFakeRule(
  state: RulesFakeState,
  id: string,
): RuleView | undefined {
  return (
    state.active.find((rule) => rule.record_id === id) ??
    state.proposed.find((rule) => rule.record_id === id) ??
    state.retired.find((rule) => rule.record_id === id)
  );
}

/** Replaces checks on an Active or Proposed fake rule. */
export function setFakeChecks(
  state: RulesFakeState,
  ruleId: string,
  checks: readonly RuleCheck[],
): RuleView | string {
  const found = findFakeRule(state, ruleId);
  if (found == null) {
    return "Rule not found.";
  }
  if (found.status !== "active" && found.status !== "proposed") {
    return "Only Active or Proposed rules can change checks.";
  }
  if (checks.length > 10) {
    return "A rule can have at most 10 checks.";
  }
  for (const check of checks) {
    if (check.reference.includes("missing")) {
      const path = check.reference.split("#")[0] ?? check.reference;
      return `no tracked file ${path}`;
    }
  }
  const next: RuleView = {
    ...found,
    enforced_by: checks.map((check) => ({ ...check })),
    updated_at: Date.now(),
  };
  state.active = state.active.map((rule) =>
    rule.record_id === ruleId ? next : rule,
  );
  state.proposed = state.proposed.map((rule) =>
    rule.record_id === ruleId ? next : rule,
  );
  return next;
}

export function checkFakeIssues(
  state: RulesFakeState,
  input: RuleInput,
  exclude: string | undefined,
): RuleIssue[] {
  const hay = `${input.title} ${input.body}`.toLowerCase();
  if (!hay.includes("thiserror")) {
    return [];
  }
  const other = state.active.find(
    (rule) =>
      rule.record_id !== exclude && rule.title.toLowerCase().includes("thiserror"),
  );
  if (other == null) {
    return [];
  }
  return [
    {
      kind: "duplicate",
      other: other.record_id,
      other_title: other.title,
      similarity: 0.81,
    },
  ];
}

export function ruleFromInput(
  input: RuleInput,
  status: RecordStatus,
): RuleView {
  return {
    record_id: `50000000-0000-4000-8000-${String(Date.now()).slice(-12).padStart(12, "0")}`,
    title: input.title,
    body: input.body,
    tags: [...input.tags],
    status,
    scope: input.scope,
    source: "user",
    proposed_by: { type: "user" },
    enforced_by: [],
    created_at: Date.now(),
    updated_at: Date.now(),
  };
}

export function approveFakeRule(
  state: RulesFakeState,
  ruleId: string,
  edit: RuleInput | undefined,
): RuleView | undefined {
  const found = state.proposed.find((rule) => rule.record_id === ruleId);
  if (found == null) {
    return undefined;
  }
  const next: RuleView = {
    ...found,
    status: "active",
    title: edit?.title ?? found.title,
    body: edit?.body ?? found.body,
    tags: edit?.tags ?? found.tags,
    scope: edit?.scope ?? found.scope,
  };
  state.proposed = state.proposed.filter((rule) => rule.record_id !== ruleId);
  state.active = [next, ...state.active];
  return next;
}

export function editFakeRule(
  state: RulesFakeState,
  ruleId: string,
  input: RuleInput,
): RuleView | undefined {
  const found = state.active.find((rule) => rule.record_id === ruleId);
  if (found == null) {
    return undefined;
  }
  const next: RuleView = {
    ...found,
    title: input.title,
    body: input.body,
    tags: [...input.tags],
    scope: input.scope,
    updated_at: Date.now(),
  };
  state.active = state.active.map((rule) =>
    rule.record_id === ruleId ? next : rule,
  );
  return next;
}

export function retireFakeRule(state: RulesFakeState, ruleId: string): void {
  const found = [...state.active, ...state.proposed].find((rule) => rule.record_id === ruleId);
  state.active = state.active.filter((rule) => rule.record_id !== ruleId);
  state.proposed = state.proposed.filter((rule) => rule.record_id !== ruleId);
  if (found != null) {
    state.retired = [{ ...found, status: "retired", updated_at: Date.now() }, ...state.retired];
  }
}

export function rejectFakeRule(state: RulesFakeState, ruleId: string): void {
  if (state.proposed.some((rule) => rule.record_id === ruleId)) {
    retireFakeRule(state, ruleId);
  }
}

/** Moves a retired fake rule back to Proposed; null when it is not retired. */
export function restoreFakeRule(state: RulesFakeState, ruleId: string): RuleView | null {
  const found = state.retired.find((rule) => rule.record_id === ruleId);
  if (found == null) {
    return null;
  }
  const next: RuleView = { ...found, status: "proposed", updated_at: Date.now() };
  state.retired = state.retired.filter((rule) => rule.record_id !== ruleId);
  state.proposed = [next, ...state.proposed];
  return next;
}

/** True when the next call of `kind` must fail; counts down the successes left. */
export function fakeFailsNow(state: RulesFakeState, kind: "approve" | "reject"): boolean {
  const key = kind === "approve" ? "approveFailAfter" : "rejectFailAfter";
  const left = state[key];
  if (left == null) {
    return false;
  }
  if (left <= 0) {
    return true;
  }
  state[key] = left - 1;
  return false;
}

export function fakeConflicts(state: RulesFakeState) {
  return sampleConflicts(state.active);
}

export function fakeStale(state: RulesFakeState) {
  const ids = new Set(state.active.map((rule) => rule.record_id));
  return sampleStale().filter((row) => ids.has(row.id));
}

/** Undoes the fake batch: every retired rule goes back to Proposed. Returns the restored count. */
export function undoFakeBatch(state: RulesFakeState): number {
  const ids = state.retired.map((rule) => rule.record_id);
  for (const id of ids) {
    restoreFakeRule(state, id);
  }
  state.lastBatch = null;
  return ids.length;
}
