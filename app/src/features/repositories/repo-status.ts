import type { RepoStatusDto } from "../../generated";

/** Chip label for dirty files or commits behind the last fetch. */
export function repoStatusLabel(status: RepoStatusDto | undefined): string {
  if (status == null) {
    return "…";
  }
  if (status.behind > 0) {
    return `${status.behind} behind`;
  }
  if (status.dirty_files > 0) {
    return `${status.dirty_files} dirty`;
  }
  if (status.ahead > 0) {
    return `${status.ahead} ahead`;
  }
  return "clean";
}

/** Status pill kind matching the repositories design. */
export function repoStatusKind(
  status: RepoStatusDto | undefined,
): "done" | "waiting" {
  if (status == null) {
    return "waiting";
  }
  if (status.behind > 0 || status.dirty_files > 0) {
    return "waiting";
  }
  return "done";
}

/** Repo whose working copy contains `cwd`, when the project has several. */
export function repoNameForCwd(
  cwd: string,
  repos: readonly { readonly name: string; readonly path: string }[],
): string | null {
  if (repos.length <= 1) {
    return null;
  }
  const match = repos.find(
    (repo) => cwd === repo.path || cwd.startsWith(`${repo.path}/`),
  );
  return match?.name ?? null;
}
