import type { RoleFilterDto, SecretDto, SecretUseDto } from "../../generated";

export const SECRETS_CALLOUT =
  "Agents get only names and descriptions. Values are injected into commands and masked in all logs. Prefer test-only credentials.";

export const REVEAL_HIDE_MS = 30_000;

/** Role chips for a secret filter. */
export function roleLabels(roles: RoleFilterDto): string[] {
  if (roles.type === "all") {
    return ["All roles"];
  }
  if (roles.roles.length === 0) {
    return ["Not granted"];
  }
  return roles.roles;
}

/** Scope chip text. */
export function scopeLabel(
  secret: SecretDto,
  repoName: (id: string) => string,
): string {
  if (secret.scope.kind === "project") {
    return "Project";
  }
  return `Repo ${repoName(secret.scope.repo)}`;
}

/** Audit result label. */
export function outcomeLabel(row: SecretUseDto): string {
  if (row.outcome === "waiting_for_user") {
    return "Waiting for you";
  }
  if (row.outcome === "denied") {
    return "Denied";
  }
  return "Injected";
}

/** Status pill kind for an audit row. */
export function outcomeKind(
  row: SecretUseDto,
): "done" | "waiting" | "failed" {
  if (row.outcome === "waiting_for_user") {
    return "waiting";
  }
  if (row.outcome === "denied") {
    return "failed";
  }
  return "done";
}
