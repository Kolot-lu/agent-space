import type { QueuedRepoDto, RepoFiles, RepoMerge } from "../../generated";
import { shortSha } from "./review-diff-stats";

/** Banner copy for a successful approve. */
export function doneMessage(
  merges: readonly RepoMerge[],
  target: string,
): string {
  if (merges.length === 0) {
    return "Approved.";
  }
  if (merges.length === 1) {
    const commit = merges[0]?.commit;
    return commit != null && commit !== ""
      ? `Merged into ${target} (${shortSha(commit)}).`
      : "Approved.";
  }
  const parts = merges.map((merge) => {
    if (merge.commit != null && merge.commit !== "") {
      return `${merge.repo_name} (${shortSha(merge.commit)})`;
    }
    return `${merge.repo_name} (nothing to merge)`;
  });
  return `Merged: ${parts.join(", ")}.`;
}

/** Title line for conflict / multi-repo refusal banners. */
export function refusalTitle(kind: string, repos: readonly RepoFiles[]): string {
  if (repos.length <= 1) {
    return `${kind} — send it back to the agent to resolve.`;
  }
  const names = repos.map((repo) => repo.repo_name).join(", ");
  return `${kind} in ${names} — send it back to the agent to resolve.`;
}

/** Banner copy after approve queued the work. */
export function queuedMessage(repos: readonly QueuedRepoDto[]): string {
  const position = repos[0]?.position;
  return position != null
    ? `Queued for merge (#${position})`
    : "Queued for merge";
}

/** Dirty-target banner body. */
export function dirtyMessage(repos: readonly RepoFiles[], target: string): string {
  if (repos.length <= 1) {
    const files = repos[0]?.files ?? [];
    return `Your ${target} checkout has uncommitted changes: ${files.join(", ")}. Commit or stash them, then approve again.`;
  }
  const parts = repos.map(
    (repo) => `${repo.repo_name}: ${repo.files.join(", ")}`,
  );
  return `Dirty target checkouts — ${parts.join("; ")}. Commit or stash, then approve again.`;
}
