import type { ChangeItemDto } from "../../generated";

export const PROPOSED_SECRET_NAME = "LOCAL_DB_URL";

/** A secret an agent proposed: names only, the value stays in the vault. */
export function proposedSecretItem(index: number, repo: string): ChangeItemDto {
  return {
    index,
    kind: {
      type: "propose_secret",
      name: PROPOSED_SECRET_NAME,
      description: "local dev database the agent created",
      scope: { kind: "repo", repo },
      env: "dev",
    },
    status: "pending",
    error: null,
    has_undo: false,
  };
}
