import type { BranchReview, FileChange } from "../../generated";

export type DiffTotals = {
  readonly added: number;
  readonly removed: number;
};

/**
 * Sums +/− across file changes.
 */
export function sumDiffTotals(files: readonly FileChange[]): DiffTotals {
  let added = 0;
  let removed = 0;
  for (const file of files) {
    added += file.added;
    removed += file.removed;
  }
  return { added, removed };
}

/**
 * True when the agent branch has no committed or dirty changes vs target.
 */
export function isNothingToMerge(review: BranchReview): boolean {
  return (
    review.commits_ahead === 0 &&
    review.files.length === 0 &&
    review.uncommitted_files === 0
  );
}

/**
 * Shortens a full commit id for banners.
 */
export function shortSha(commit: string): string {
  return commit.length <= 7 ? commit : commit.slice(0, 7);
}
