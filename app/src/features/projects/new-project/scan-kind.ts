import type { DetectedRepo, FolderScan } from "../../../generated";
import { folderBaseName } from "../project-paths";

/** Which picked-folder panel the sheet shows after a successful scan. */
export type ScanKind = "git" | "multi" | "noCommits" | "plain";

export type RepoRow = {
  readonly name: string;
  readonly branch: string | null;
  readonly isRepo: boolean;
};

/**
 * Maps a {@link FolderScan} to the sheet's content kind.
 */
export function scanKindOf(scan: FolderScan): ScanKind {
  if (scan.repos.length === 0) {
    return "plain";
  }
  if (scan.repos.length > 1) {
    return "multi";
  }
  const only = scan.repos[0]!;
  return only.has_commits ? "git" : "noCommits";
}

/**
 * True when at least one detected repo already has commits (worktrees OK).
 */
export function scanHasCommits(scan: FolderScan): boolean {
  return scan.repos.some((repo) => repo.has_commits);
}

/**
 * Repo rows for the scan panel, plus a non-repo row when `has_other_files`.
 */
export function repoRowsOf(scan: FolderScan): readonly RepoRow[] {
  const rows: RepoRow[] = scan.repos.map((repo) => repoRowOf(repo));
  if (scan.has_other_files) {
    rows.push({ name: "other files", branch: null, isRepo: false });
  }
  return rows;
}

/**
 * Title line for the "What we found" panel.
 */
export function scanTitleOf(kind: ScanKind, repoCount: number): string {
  switch (kind) {
    case "git":
    case "noCommits":
      return "git repository";
    case "plain":
      return "Plain folder";
    case "multi":
      return `Folder with ${repoCount} ${repoCount === 1 ? "repository" : "repositories"}`;
  }
}

/**
 * Help text under the scan panel for each kind.
 */
export function scanHelpOf(kind: ScanKind, repoCount: number): string {
  switch (kind) {
    case "git":
      return "Agents work on their own branches. You review and merge.";
    case "multi":
      return `One project, ${repoCount} ${repoCount === 1 ? "repository" : "repositories"}. Each agent gets its own copy of the repository it works in.`;
    case "noCommits":
      return "This repository has no commits yet. Agents need one to branch from.";
    case "plain":
      return "Keep it a plain folder: agents edit files in place. No branches, no review before changes land, no undo. One agent at a time.";
  }
}

/**
 * Default branch label for the no-commits first-commit choice.
 */
export function defaultBranchOf(scan: FolderScan): string {
  const branch = scan.repos[0]?.default_branch;
  if (branch != null && branch !== "") {
    return branch;
  }
  return "main";
}

function repoRowOf(repo: DetectedRepo): RepoRow {
  return {
    name: folderBaseName(repo.path) || "repository",
    branch: repo.default_branch ?? null,
    isRepo: true,
  };
}
