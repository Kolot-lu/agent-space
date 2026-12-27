import type {
  ChangeItemDto,
  ChangeKindDto,
  ItemStatusDto,
} from "../../generated";
import type { StatusKind } from "../../ui";
import {
  copyAttachmentLabel,
  fileName,
  proposedSecretLabel,
  proposedSecretSource,
  roleFilterLabel,
  roleModelLabel,
} from "./change-item-labels";

/** Review groups from the onboarding summary, in display order. */
export const CHANGE_GROUPS = [
  "rules",
  "roles",
  "secrets",
  "indexing",
  "plan",
  "autonomy",
  "tooling",
  "project",
  "files",
] as const;

export type ChangeGroupId = (typeof CHANGE_GROUPS)[number];

export type ChangeItemAction = "approve" | "reject" | "undo" | "retry";

export type ChangeItemView = {
  readonly group: ChangeGroupId;
  readonly groupLabel: string;
  readonly label: string;
  readonly source: string;
  readonly secretKeys: readonly string[];
  /** Repo-relative image path of a `set_project_icon` item, else null. */
  readonly iconFile: string | null;
  /** One line per imported item whose status disagrees with the code, else empty. */
  readonly mismatches: readonly string[];
  readonly badge: string;
  readonly badgeKind: StatusKind;
  readonly error: string | null;
  readonly actions: readonly ChangeItemAction[];
};

const GROUP_LABEL: Record<ChangeGroupId, string> = {
  rules: "Rules",
  roles: "Roles & models",
  secrets: "Secrets",
  indexing: "Indexing",
  plan: "Plan import",
  autonomy: "Autonomy",
  tooling: "MCP servers and skills",
  project: "Project icon",
  files: "Files",
};

/** Heading of a review group. */
export function groupLabel(group: ChangeGroupId): string {
  return GROUP_LABEL[group];
}

/**
 * Maps one changeset item to group, copy, badge and actions.
 * Secret values are never part of the DTO; only key names are returned.
 */
export function mapChangeItem(item: ChangeItemDto): ChangeItemView {
  const group = groupOf(item.kind);
  return {
    group,
    groupLabel: GROUP_LABEL[group],
    label: labelOf(item.kind),
    source: sourceOf(item.kind),
    secretKeys: secretKeysOf(item.kind),
    iconFile: item.kind.type === "set_project_icon" ? item.kind.relative : null,
    mismatches: mismatchesOf(item.kind),
    badge: badgeOf(item),
    badgeKind: badgeKindOf(item.status),
    error: item.status === "failed" ? item.error : null,
    actions: actionsOf(item),
  };
}

export function groupOf(kind: ChangeKindDto): ChangeGroupId {
  switch (kind.type) {
    case "propose_rule":
      return "rules";
    case "set_role_model":
    case "set_repo_roles":
    case "set_repo_access":
    case "set_primary_repo":
      return "roles";
    case "import_secrets":
    case "set_secret_roles":
    case "propose_secret":
      return "secrets";
    case "start_indexing":
      return "indexing";
    case "import_plan":
      return "plan";
    case "set_autonomy":
      return "autonomy";
    case "add_mcp_server":
    case "set_mcp_server_enabled":
    case "set_mcp_server_roles":
    case "remove_mcp_server":
    case "add_skill":
    case "set_skill_roles":
    case "remove_skill":
    case "attach_skill":
      return "tooling";
    case "copy_attachment":
    case "set_project_icon":
      return "project";
  }
}

export function pendingItemCount(
  items: readonly { readonly status: ItemStatusDto }[],
): number {
  return items.filter((item) => item.status === "pending").length;
}

export function pendingChangesLabel(count: number): string {
  if (count === 1) {
    return "1 change needs approval";
  }
  return `${count} changes need approval`;
}

function labelOf(kind: ChangeKindDto): string {
  switch (kind.type) {
    case "propose_rule":
      return kind.input.title;
    case "set_role_model":
      return roleModelLabel(kind.role, kind.choice);
    case "start_indexing":
      return "Start code-map indexing";
    case "import_plan":
      return importPlanLabel(kind.summary);
    case "import_secrets":
      return `Legacy .env import (no longer supported): ${kind.items.length} ${kind.items.length === 1 ? "key" : "keys"} from ${kind.relative}`;
    case "set_autonomy":
      return `Set autonomy to ${kind.policy.mode}`;
    case "add_mcp_server":
      return `Add MCP server ${kind.input.name}`;
    case "set_mcp_server_enabled":
      return kind.enabled
        ? `Enable MCP server ${kind.name}`
        : `Disable MCP server ${kind.name}`;
    case "set_mcp_server_roles":
      return `Set MCP server ${kind.name} roles`;
    case "remove_mcp_server":
      return `Remove MCP server ${kind.name}`;
    case "add_skill":
      return `Add skill ${kind.input.name}`;
    case "set_skill_roles":
      return `Set skill ${kind.name} roles`;
    case "remove_skill":
      return `Remove skill ${kind.name}`;
    case "attach_skill":
      return `Attach skill ${kind.skill}`;
    case "set_secret_roles":
      return `Allow ${roleFilterLabel(kind.roles)} to use secret ${kind.name}`;
    case "copy_attachment":
      return copyAttachmentLabel(kind.name, kind.repo, kind.target, kind.overwrite);
    case "set_repo_roles":
      return `Set repo ${kind.name || kind.repo} roles`;
    case "set_repo_access":
      return repoAccessLabel(kind);
    case "set_primary_repo":
      return `Set primary repo ${kind.name || kind.repo}`;
    case "set_project_icon":
      return `Use ${fileName(kind.relative)} as the project icon`;
    case "propose_secret":
      return proposedSecretLabel(kind);
  }
}

function sourceOf(kind: ChangeKindDto): string {
  switch (kind.type) {
    case "propose_rule":
      return kind.input.tags[0] ?? "rule proposal";
    case "import_secrets":
      return kind.relative;
    case "set_role_model":
      return kind.role;
    case "start_indexing":
      return "code map";
    case "import_plan":
      return kind.summary.files.join(", ");
    case "set_autonomy":
      return "autonomy policy";
    case "add_mcp_server":
      return kind.input.name;
    case "set_mcp_server_enabled":
    case "set_mcp_server_roles":
    case "remove_mcp_server":
      return kind.name;
    case "add_skill":
      return kind.input.name;
    case "set_skill_roles":
    case "remove_skill":
      return kind.name;
    case "attach_skill":
      return kind.skill;
    case "set_secret_roles":
      return kind.name;
    case "copy_attachment":
      return kind.target;
    case "set_project_icon":
      return kind.relative;
    case "set_repo_roles":
    case "set_repo_access":
    case "set_primary_repo":
      return kind.name || kind.repo;
    case "propose_secret":
      return proposedSecretSource(kind);
  }
}

type PlanSummary = Extract<ChangeKindDto, { type: "import_plan" }>["summary"];

function importPlanLabel(summary: PlanSummary): string {
  const counts = `${summary.phases} phases, ${summary.nodes} nodes, ${summary.tasks} tasks`;
  return `Import plan: ${counts} (${summary.done} done, ${summary.in_progress} in progress)`;
}

const VERDICT_TEXT: Record<string, string> = {
  marked_done_looks_missing: "marked done, looks missing",
  marked_todo_looks_done: "marked todo, looks done",
};

function mismatchesOf(kind: ChangeKindDto): readonly string[] {
  if (kind.type !== "import_plan") {
    return [];
  }
  const lines = kind.summary.mismatches.map(
    (item) =>
      `${item.title} (${item.file}:${item.line}) — ${VERDICT_TEXT[item.verdict] ?? item.verdict}`,
  );
  if (kind.summary.more_mismatches > 0) {
    lines.push(`… ${kind.summary.more_mismatches} more`);
  }
  return lines;
}

function secretKeysOf(kind: ChangeKindDto): readonly string[] {
  if (kind.type !== "import_secrets") {
    return [];
  }
  return kind.items.map((item) => item.name);
}

const ACCESS_NAME = { write: "Write", read: "Read", none: "None" } as const;
const ACCESS_RANK = { write: 2, read: 1, none: 0 } as const;

type RepoAccessKind = Extract<ChangeKindDto, { type: "set_repo_access" }>;

/**
 * "Repo access · backend: write to api (was none)" — new access first, old one when known.
 * A reset names the default it leads to.
 */
function repoAccessLabel(kind: RepoAccessKind): string {
  const repo = kind.name || kind.repo;
  const what = kind.reset
    ? `reset ${repo} to default, ${ACCESS_NAME[kind.access].toLowerCase()}`
    : kind.access === "write"
      ? `write to ${repo}`
      : kind.access === "read"
        ? `read ${repo}`
        : `no access to ${repo}`;
  const was = kind.from == null ? "" : ` (was ${ACCESS_NAME[kind.from].toLowerCase()})`;
  return `Repo access · ${kind.role}: ${what}${was}`;
}

/** Narrowing access never needs approval, so the daemon applies it as safe. */
function isSafeNarrowing(kind: ChangeKindDto): boolean {
  return (
    kind.type === "set_repo_access" &&
    kind.from != null &&
    ACCESS_RANK[kind.access] < ACCESS_RANK[kind.from]
  );
}

function badgeOf(item: ChangeItemDto): string {
  if (item.status === "applied") {
    return isSafeNarrowing(item.kind) ? "Applied · safe" : "Applied";
  }
  if (item.status === "pending") {
    return item.kind.type === "import_secrets"
      ? "No longer supported · reject it"
      : "Needs approval · sensitive";
  }
  if (item.status === "rejected") {
    return "Rejected";
  }
  if (item.status === "failed") {
    return "Failed";
  }
  return "Undone";
}

function badgeKindOf(status: ItemStatusDto): StatusKind {
  if (status === "applied") {
    return "done";
  }
  if (status === "pending") {
    return "waiting";
  }
  if (status === "failed" || status === "rejected") {
    return "failed";
  }
  return "idle";
}

function actionsOf(item: ChangeItemDto): readonly ChangeItemAction[] {
  // `.env` import was removed: an old pending item can only be rejected, never applied.
  if (item.kind.type === "import_secrets" && item.status !== "applied") {
    return item.status === "pending" ? ["reject"] : [];
  }
  if (item.status === "pending") {
    return ["approve", "reject"];
  }
  if (item.status === "applied" && item.has_undo) {
    return ["undo"];
  }
  if (item.status === "failed") {
    return ["retry"];
  }
  return [];
}
