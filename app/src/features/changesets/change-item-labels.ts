/** Row label helpers for changeset items. */

import type { ChangeKindDto, RoleFilterDto } from "../../generated";

type ProposedSecret = Extract<ChangeKindDto, { type: "propose_secret" }>;

/** "Add secret DB_URL — local database"; the value is never part of the item. */
export function proposedSecretLabel(kind: ProposedSecret): string {
  const what = kind.existing == null ? "Add secret" : "New value for secret";
  const about = kind.description === "" ? "" : ` — ${kind.description}`;
  return `${what} ${kind.name}${about}`;
}

/** "dev · repo scope · value hidden". */
export function proposedSecretSource(kind: ProposedSecret): string {
  const scope = kind.scope.kind === "project" ? "whole project" : "repo scope";
  return `${kind.env} · ${scope} · value hidden`;
}

export function copyAttachmentLabel(
  name: string,
  repo: string,
  target: string,
  overwrite: boolean,
): string {
  let label = `Copy ${name} into ${repo}/${target}`;
  if (overwrite) {
    label += " (overwrites files)";
  }
  if (target.split(/[/\\]/).some((part) => part.startsWith("."))) {
    label += " (hidden folder)";
  }
  return label;
}

export function roleModelLabel(
  role: string,
  choice: { readonly provider: string; readonly model: string } | null,
): string {
  if (choice == null) {
    return `Clear model for ${role}`;
  }
  return `${role}: ${choice.provider} / ${choice.model}`;
}

/** Last path segment of a repo-relative file. */
export function fileName(relative: string): string {
  return relative.split(/[/\\]/).pop() || relative;
}

/** "all", or the role names joined. */
export function roleFilterLabel(roles: RoleFilterDto): string {
  if (roles.type === "all") {
    return "all";
  }
  return roles.roles.join(", ");
}
