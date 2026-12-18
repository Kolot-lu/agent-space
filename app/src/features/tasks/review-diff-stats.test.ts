import { expect, test } from "nsh/test";
import type { BranchReview, FileChange } from "../../generated";
import {
  isNothingToMerge,
  shortSha,
  sumDiffTotals,
} from "./review-diff-stats";

const FILES: FileChange[] = [
  { path: "a.rs", added: 10, removed: 2, binary: false },
  { path: "b.bin", added: 0, removed: 0, binary: true },
];

test("sumDiffTotals adds line counts", () => {
  expect(sumDiffTotals(FILES)).toEqual({ added: 10, removed: 2 });
});

test("isNothingToMerge is true only for an empty branch", () => {
  const empty: BranchReview = {
    branch: "kas/x",
    target: "main",
    commits_ahead: 0,
    files: [],
    uncommitted_files: 0,
    conflicts: [],
  };
  expect(isNothingToMerge(empty)).toBe(true);
  expect(
    isNothingToMerge({ ...empty, commits_ahead: 1 }),
  ).toBe(false);
  expect(isNothingToMerge({ ...empty, files: FILES })).toBe(false);
  expect(isNothingToMerge({ ...empty, uncommitted_files: 1 })).toBe(false);
});

test("shortSha keeps short ids and trims long ones", () => {
  expect(shortSha("abc")).toBe("abc");
  expect(shortSha("abcdef0123456789")).toBe("abcdef0");
});
