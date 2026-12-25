import type { ProjectRepo, RepoAccess } from "../../generated";

export const ACCESS_LABEL: Record<RepoAccess, string> = {
  write: "Write",
  read: "Read",
  none: "None",
};

/** Matrix dropdown options, most access first. */
export const ACCESS_OPTIONS: readonly { readonly value: RepoAccess; readonly label: string }[] = [
  { value: "write", label: ACCESS_LABEL.write },
  { value: "read", label: ACCESS_LABEL.read },
  { value: "none", label: ACCESS_LABEL.none },
];

/** A role's access to a repo: `roles` write, `readers` read, otherwise none. */
export function accessOf(repo: ProjectRepo, role: string): RepoAccess {
  if ((repo.roles ?? []).includes(role)) {
    return "write";
  }
  return (repo.readers ?? []).includes(role) ? "read" : "none";
}
