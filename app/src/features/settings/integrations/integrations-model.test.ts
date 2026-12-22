import { expect, test } from "nsh/test";
import {
  missingScope,
  prRows,
  upsertLink,
  withImportLabel,
  withOverride,
  withToggle,
} from "./integrations-model";
import { BACKEND_REPO } from "../../repositories/sample-fixtures";
import { SHOP_TASKS, shopView, prLink } from "./integrations-fixtures";

test("missingScope names the required scope, ignores empty scope lists", () => {
  expect(missingScope("github", ["repo", "workflow"])).toBeNull();
  expect(missingScope("github", ["read:user"])).toBe("repo");
  expect(missingScope("gitlab", ["read_api"])).toBe("api");
  expect(missingScope("github", [])).toBeNull();
  expect(missingScope("github", null)).toBeNull();
});

test("settings helpers change one thing and keep the rest", () => {
  const base = shopView().settings;
  expect(withToggle(base, "require_ci_green", false).merge.require_ci_green).toBe(false);
  expect(withToggle(base, "require_ci_green", false).pr_on_approve).toBe(true);
  expect(withImportLabel(base, "  ").import_label).toBeUndefined();
  expect(withImportLabel(base, " bots ").import_label).toBe("bots");
  const mapped = withOverride(base, BACKEND_REPO, "acme/other");
  expect(mapped.repos).toContainEqual({ repo: BACKEND_REPO, slug: "acme/other" });
  expect(withOverride(mapped, BACKEND_REPO, "").repos).toEqual([]);
});

test("prRows lists newest first with status text and fix task", () => {
  const rows = prRows(shopView(), SHOP_TASKS);
  expect(rows.map((row) => row.number)).toEqual([42, 41, 38]);
  expect(rows.map((row) => row.statusText)).toEqual([
    "CI passing",
    "Merged",
    "CI failed · fix task Fix: money rounding",
  ]);
  expect(rows[0]!.repoName).toBe("backend");
});

test("blocked and closed links show their reason", () => {
  const view = shopView();
  const blocked = upsertLink(view, { ...prLink(42), blocked: "review required" });
  expect(prRows(blocked, SHOP_TASKS)[0]!.statusText).toBe(
    "Blocked · review required",
  );
  const closed = upsertLink(view, { ...prLink(42), state: "closed" });
  expect(prRows(closed, SHOP_TASKS)[0]!.statusText).toBe("Closed");
});
