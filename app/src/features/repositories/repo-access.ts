import type { ProjectRepo, RepoAccess } from "../../generated";

/** Matrix cell order: Write → Read → None → Write. */
const NEXT: Record<RepoAccess, RepoAccess> = {
  write: "read",
  read: "none",
  none: "write",
};

export const ACCESS_LABEL: Record<RepoAccess, string> = {
  write: "Write",
  read: "Read",
  none: "None",
};

export const ACCESS_ICON: Record<RepoAccess, "pencil" | "eye" | "minus"> = {
  write: "pencil",
  read: "eye",
  none: "minus",
};

export function nextAccess(access: RepoAccess): RepoAccess {
  return NEXT[access];
}

/** A role's access to a repo: `roles` write, `readers` read, otherwise none. */
export function accessOf(repo: ProjectRepo, role: string): RepoAccess {
  if ((repo.roles ?? []).includes(role)) {
    return "write";
  }
  return (repo.readers ?? []).includes(role) ? "read" : "none";
}
