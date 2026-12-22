import { expect, test } from "nsh/test";
import { repoNameForCwd, repoStatusKind, repoStatusLabel } from "./repo-status";

test("status label prefers behind, then dirty, then clean", () => {
  expect(repoStatusLabel({ repo: "r", dirty_files: 0, ahead: 0, behind: 2 })).toBe(
    "2 behind",
  );
  expect(repoStatusLabel({ repo: "r", dirty_files: 3, ahead: 0, behind: 0 })).toBe(
    "3 dirty",
  );
  expect(repoStatusLabel({ repo: "r", dirty_files: 0, ahead: 0, behind: 0 })).toBe(
    "clean",
  );
  expect(repoStatusKind({ repo: "r", dirty_files: 0, ahead: 1, behind: 0 })).toBe(
    "done",
  );
});

test("repo chip is omitted for a single repository", () => {
  expect(
    repoNameForCwd("/code/shop/backend", [
      { name: "main", path: "/code/shop" },
    ]),
  ).toBe(null);
});

test("repo chip names the working copy that contains cwd", () => {
  expect(
    repoNameForCwd("/code/shop/backend/crates", [
      { name: "backend", path: "/code/shop/backend" },
      { name: "frontend", path: "/code/shop/frontend" },
    ]),
  ).toBe("backend");
});
