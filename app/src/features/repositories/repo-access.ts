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

/** What a role gets on a repo, and whether someone chose it. */
export type EffectiveAccess = {
  readonly access: RepoAccess;
  readonly chosen: boolean;
};

/**
 * What the role gets on the repo without a choice, as the daemon counts it: write on the
 * primary repo for a role that writes in no other repo, none otherwise.
 */
export function defaultAccess(
  repos: readonly ProjectRepo[],
  repo: ProjectRepo,
  role: string,
): RepoAccess {
  const writesElsewhere = repos.some(
    (item) => item.id !== repo.id && (item.roles ?? []).includes(role),
  );
  return repo.primary === true && !writesElsewhere ? "write" : "none";
}

/** The choice (`roles` = write, `readers` = read, `denied` = none), else the default. */
export function effectiveAccess(
  repos: readonly ProjectRepo[],
  repo: ProjectRepo,
  role: string,
): EffectiveAccess {
  if ((repo.roles ?? []).includes(role)) {
    return { access: "write", chosen: true };
  }
  if ((repo.readers ?? []).includes(role)) {
    return { access: "read", chosen: true };
  }
  if ((repo.denied ?? []).includes(role)) {
    return { access: "none", chosen: true };
  }
  return { access: defaultAccess(repos, repo, role), chosen: false };
}

export function accessText(effective: EffectiveAccess): string {
  const label = ACCESS_LABEL[effective.access];
  return effective.chosen ? label : `Default (${label})`;
}
