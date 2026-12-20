import type {
  Agent,
  RecordVersion,
  RuleCheck,
  RuleScope,
  RuleSource,
  RuleView,
  Sender,
  StaleReason,
} from "../../generated";
import type { IconName } from "../../ui";
import { formatRelativeTime } from "../memory";
import { checkReferenceLabel } from "./rules-check-copy";

/** Hygiene threshold from the rules contract (`STALE_WEEKS`). */
export const STALE_WEEKS = 8;

export const RULE_CHECK_DEBOUNCE_MS = 250;

export type ScopeKind = "all" | "project" | "role" | "module" | "glob";

export const SCOPE_KINDS: readonly { readonly id: ScopeKind; readonly label: string }[] =
  [
    { id: "all", label: "All" },
    { id: "project", label: "Project" },
    { id: "role", label: "Role" },
    { id: "module", label: "Module" },
    { id: "glob", label: "Files" },
  ];

export type PlanNodeName = {
  readonly id: string;
  readonly title: string;
  readonly kind: string;
};

/** Scope kind used by the Active filters. */
export function scopeKindOf(scope: RuleScope): Exclude<ScopeKind, "all"> {
  return scope.type;
}

/** Icon for a rule scope chip. */
export function scopeIcon(scope: RuleScope): IconName {
  if (scope.type === "project") {
    return "layers";
  }
  if (scope.type === "role") {
    return "user";
  }
  if (scope.type === "module") {
    return "plan";
  }
  return "folder";
}

/** Human label for a rule scope. */
export function scopeLabel(
  scope: RuleScope,
  nodes: readonly PlanNodeName[],
): string {
  if (scope.type === "project") {
    return "Whole project";
  }
  if (scope.type === "role") {
    return `Role ${scope.value}`;
  }
  if (scope.type === "module") {
    const node = nodes.find((item) => item.id === scope.value);
    return node != null ? `Module ${node.title}` : "Module";
  }
  return `Files ${scope.value}`;
}

/** Enforcing check names, or Advice when none are linked. */
export function enforcedLabel(checks: readonly RuleCheck[]): string {
  if (checks.length === 0) {
    return "Advice";
  }
  return checks.map((check) => checkReferenceLabel(check)).join(", ");
}

/** Last-used line from `last_matched_at` only. */
export function deliveredLabel(
  lastMatchedAt: number | undefined,
  nowMs: number,
): string {
  if (lastMatchedAt == null) {
    return "not used yet";
  }
  return `last used ${formatRelativeTime(lastMatchedAt, nowMs)}`;
}

/** Inspector value under the “Last used” label. */
export function lastUsedValue(
  lastMatchedAt: number | undefined,
  nowMs: number,
): string {
  if (lastMatchedAt == null) {
    return "Not used yet";
  }
  return formatRelativeTime(lastMatchedAt, nowMs);
}

/** Updated column: relative time of the last content change. */
export function updatedLabel(updatedAt: number, nowMs: number): string {
  return formatRelativeTime(updatedAt, nowMs);
}

const SOURCE_LABEL: Record<RuleSource, string> = {
  user: "You",
  coordinator: "Coordinator",
  agent: "Agent",
  import: "Imported",
  correction: "From a correction",
};

/** Source line for the inspector. */
export function sourceLabel(source: RuleSource): string {
  return SOURCE_LABEL[source];
}

/** Proposer name for a proposal card. */
export function senderLabel(sender: Sender, agents: readonly Agent[]): string {
  if (sender.type === "user") {
    return "You";
  }
  if (sender.type === "system") {
    return "System";
  }
  return agents.find((agent) => agent.id === sender.id)?.name ?? "Agent";
}

/** One stale reason as a sentence. Both wire reasons are shown when present. */
export function staleReasonLabel(reason: StaleReason): string {
  if (reason.type === "unmatched") {
    return `Not matched by any task for ${reason.weeks} weeks`;
  }
  if (reason.type === "unconfirmed") {
    return `Not confirmed for ${reason.weeks} weeks`;
  }
  if (reason.type === "dead_glob") {
    return `Scope ${reason.value} matches no tracked file`;
  }
  if (reason.type === "dead_check") {
    return `Check file is gone: ${reason.value}`;
  }
  return "Module no longer exists";
}

/** Footnote under the Stale table, with the contract threshold. */
export function staleFootnote(): string {
  return `Stale = not matched or not confirmed for ${STALE_WEEKS} weeks, or its scope points to a path or module that no longer exists.`;
}

/** Header counters: active · proposed · conflict(s) · stale. */
export function countersLine(counts: {
  readonly active: number;
  readonly proposed: number;
  readonly conflicts: number;
  readonly stale: number;
}): string {
  return [
    counted(counts.active, "active", "active"),
    counted(counts.proposed, "proposed", "proposed"),
    counted(counts.conflicts, "conflict", "conflicts"),
    counted(counts.stale, "stale", "stale"),
  ].join(" · ");
}

/** `1 conflict` / `2 conflicts`, and the same pattern for other counters. */
export function counted(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`;
}

/** Unique tags from a rule list, sorted. */
export function uniqueTags(rules: readonly RuleView[]): string[] {
  const tags = new Set<string>();
  for (const rule of rules) {
    for (const tag of rule.tags) {
      tags.add(tag);
    }
  }
  return [...tags].sort();
}

/** History heading for a record version. */
export function historyHeading(
  version: RecordVersion,
  current: boolean,
  only: boolean,
): string {
  if (current && only) {
    return "Created";
  }
  if (current) {
    return "Current";
  }
  if (version.status === "superseded") {
    return "Superseded";
  }
  return version.status;
}
