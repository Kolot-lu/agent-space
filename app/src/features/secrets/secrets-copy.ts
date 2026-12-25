import type { RoleFilterDto, SecretDto, SecretUseDto } from "../../generated";

export const SECRETS_CALLOUT =
  "Secrets here are given to agents for local work. Agents can use them and may be able to read them. Don't add production keys (AWS, production databases). Values are masked in logs. Your repositories' .env files stay yours: agents never read them.";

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
