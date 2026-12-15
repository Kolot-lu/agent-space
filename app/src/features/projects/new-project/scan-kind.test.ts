import { expect, test } from "nsh/test";
import type { FolderScan } from "../../../generated";
import {
  defaultBranchOf,
  repoRowsOf,
  scanHasCommits,
  scanHelpOf,
  scanKindOf,
  scanTitleOf,
} from "./scan-kind";

function scan(partial: Partial<FolderScan> & Pick<FolderScan, "repos">): FolderScan {
  return {
    root: partial.root ?? "/tmp/demo",
    root_is_repo: partial.root_is_repo ?? partial.repos.length > 0,
    repos: partial.repos,
    has_other_files: partial.has_other_files ?? false,
  };
}

test("scanKindOf maps each FolderScan shape", () => {
  expect(
    scanKindOf(
      scan({
        repos: [
          {
            path: "/tmp/demo",
            has_commits: true,
            default_branch: "main",
          },
        ],
      }),
    ),
  ).toBe("git");
  expect(
    scanKindOf(
      scan({
        repos: [{ path: "/tmp/demo", has_commits: false }],
      }),
    ),
  ).toBe("noCommits");
  expect(
    scanKindOf(
      scan({
        repos: [
          { path: "/tmp/demo/backend", has_commits: true, default_branch: "main" },
          { path: "/tmp/demo/frontend", has_commits: true, default_branch: "main" },
        ],
      }),
    ),
  ).toBe("multi");
  expect(scanKindOf(scan({ repos: [], root_is_repo: false }))).toBe("plain");
});

test("scanHelpOf and scanTitleOf use the real repo count", () => {
  expect(scanTitleOf("multi", 3)).toBe("Folder with 3 repositories");
  expect(scanHelpOf("multi", 3)).toContain("One project, 3 repositories");
  expect(scanHelpOf("git", 1)).toBe(
    "Agents work on their own branches. You review and merge.",
  );
  expect(scanHelpOf("plain", 0)).toContain("Keep it a plain folder");
  expect(scanHelpOf("noCommits", 1)).toContain("no commits yet");
});

test("repoRowsOf adds a non-repo row when has_other_files", () => {
  const rows = repoRowsOf(
    scan({
      has_other_files: true,
      repos: [
        { path: "/tmp/demo/backend", has_commits: true, default_branch: "main" },
        { path: "/tmp/demo/frontend", has_commits: true, default_branch: "develop" },
      ],
    }),
  );
  expect(rows).toEqual([
    { name: "backend", branch: "main", isRepo: true },
    { name: "frontend", branch: "develop", isRepo: true },
    { name: "other files", branch: null, isRepo: false },
  ]);
});

test("scanHasCommits and defaultBranchOf", () => {
  expect(
    scanHasCommits(
      scan({ repos: [{ path: "/tmp/x", has_commits: false }] }),
    ),
  ).toBe(false);
  expect(
    scanHasCommits(
      scan({
        repos: [
          { path: "/tmp/a", has_commits: false },
          { path: "/tmp/b", has_commits: true },
        ],
      }),
    ),
  ).toBe(true);
  expect(
    defaultBranchOf(
      scan({ repos: [{ path: "/tmp/x", has_commits: false, default_branch: "develop" }] }),
    ),
  ).toBe("develop");
  expect(
    defaultBranchOf(scan({ repos: [{ path: "/tmp/x", has_commits: false }] })),
  ).toBe("main");
});
