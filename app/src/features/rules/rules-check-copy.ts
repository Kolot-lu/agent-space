import type { CheckKind, RecordStatus, RuleCheck, RuleSource } from "../../generated";
import type { IconName } from "../../ui";

/** Contract cap: a rule may point at most this many checks. */
export const MAX_RULE_CHECKS = 10;

export const CHECK_KINDS: readonly CheckKind[] = [
  "git_hook",
  "lint_config",
  "ci_step",
  "daemon",
];

export const DAEMON_CHECKS: readonly {
  readonly value: string;
  readonly label: string;
}[] = [
  { value: "owned_paths_only", label: "Owned paths only" },
  { value: "tests_pass", label: "Tests pass" },
];

const KIND_LABEL: Record<CheckKind, string> = {
  git_hook: "Git hook",
  lint_config: "Lint config",
  ci_step: "CI step",
  daemon: "Daemon check",
};

const KIND_ICON: Record<CheckKind, IconName> = {
  git_hook: "branch",
  lint_config: "code",
  ci_step: "activity",
  daemon: "cpu",
};

const KIND_HINT: Record<CheckKind, string> = {
  git_hook:
    "Hook name (pre-commit, pre-push, …) or a tracked script path, e.g. .githooks/pre-commit",
  lint_config:
    "Tracked config file, optionally #key, e.g. clippy.toml or .eslintrc.json#rules.no-console",
  ci_step:
    "Workflow file #job or step, e.g. .github/workflows/ci.yml#clippy",
  daemon: "",
};

/** Human label for a check kind. */
export function checkKindLabel(kind: CheckKind): string {
  return KIND_LABEL[kind];
}

/** Icon for a check kind row. */
export function checkKindIcon(kind: CheckKind): IconName {
  return KIND_ICON[kind];
}

/** Format hint under the reference field; empty for daemon checks. */
export function checkKindHint(kind: CheckKind): string {
  return KIND_HINT[kind];
}

/** Daemon ids shown as product names; other references stay as stored. */
export function checkReferenceLabel(check: RuleCheck): string {
  if (check.kind === "daemon") {
    const match = DAEMON_CHECKS.find((item) => item.value === check.reference);
    return match?.label ?? check.reference;
  }
  return check.reference;
}

/** Soft wrap opportunities after `/` and `#` so long paths stay readable. */
export function checkReferenceDisplay(check: RuleCheck): string {
  return checkReferenceLabel(check).replaceAll("/", "/\u200b").replaceAll("#", "#\u200b");
}

/** Kind options for the Edit checks picker. */
export function checkKindOptions(): { value: CheckKind; label: string }[] {
  return CHECK_KINDS.map((kind) => ({
    value: kind,
    label: checkKindLabel(kind),
  }));
}

/** Active and Proposed rules can change their checks. */
export function canEditChecks(status: RecordStatus): boolean {
  return status === "active" || status === "proposed";
}

const PROPOSAL_SOURCE: Record<RuleSource, string> = {
  user: "You",
  coordinator: "Coordinator",
  agent: "Agent",
  import: "Imported",
  correction: "From repeated review comments",
};

/** Proposed-card source line; corrections get their own wording. */
export function proposalSourceLine(source: RuleSource): string {
  return PROPOSAL_SOURCE[source];
}

/** Chip label for a rule status. */
export function ruleStatusLabel(status: RecordStatus): string {
  if (status === "active") {
    return "Active";
  }
  if (status === "proposed") {
    return "Proposed";
  }
  if (status === "retired") {
    return "Retired";
  }
  return "Superseded";
}
