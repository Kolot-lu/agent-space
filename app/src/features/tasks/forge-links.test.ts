import { expect, test } from "nsh/test";
import type { ForgeLinkDto } from "../../generated";
import { openThreads, prChipOf, prStatusText, pullRequestsOf, upsertLink } from "./forge-links";
import { FIX_TASK, PR_LINK, PR_TASK, prLinks } from "./forge-pr-fixtures";

const [PR, THREAD] = prLinks() as [ForgeLinkDto, ForgeLinkDto];

test("pullRequestsOf keeps only the task's pull requests, open first", () => {
  const merged = { ...PR, id: "x", state: "merged" as const };
  expect(pullRequestsOf([merged, PR, THREAD], PR_TASK).map((l) => l.id)).toEqual([PR_LINK, "x"]);
  expect(pullRequestsOf([PR, THREAD], FIX_TASK)).toEqual([]);
});

test("upsertLink adds new links and replaces known ones", () => {
  const changed = { ...PR, ci: { type: "pending" } as const };
  expect(upsertLink([PR], changed)).toEqual([changed]);
  expect(upsertLink([PR], THREAD)).toHaveLength(2);
});

test("prStatusText reads CI for open pull requests and the final state otherwise", () => {
  expect(prStatusText(PR)).toBe("CI passing");
  expect(prStatusText({ ...PR, ci: { type: "pending" } })).toBe("CI running");
  expect(prStatusText({ ...PR, ci: { type: "failure", checks: ["unit"] } })).toBe("CI failed");
  expect(prStatusText({ ...PR, ci: { type: "none" } })).toBe("No CI");
  expect(prStatusText({ ...PR, state: "merged" })).toBe("Merged");
  expect(prStatusText({ ...PR, state: "closed" })).toBe("Closed");
});

test("prChipOf warns on a block and fails on red CI", () => {
  expect(prChipOf(PR)).toMatchObject({ label: "PR #42 · CI passing", tone: "default" });
  expect(prChipOf({ ...PR, blocked: "review required" }).tone).toBe("warning");
  expect(prChipOf({ ...PR, ci: { type: "failure", checks: ["unit"] } }).tone).toBe("fail");
  expect(prChipOf({ ...PR, blocked: "x" }).accessibilityLabel).toContain("blocked: x");
});

test("openThreads counts unresolved threads of the same pull request", () => {
  expect(openThreads([PR, THREAD], PR)).toBe(1);
  expect(openThreads([PR, { ...THREAD, state: "closed" }], PR)).toBe(0);
  expect(openThreads([PR, { ...THREAD, repo: "other" }], PR)).toBe(0);
});
