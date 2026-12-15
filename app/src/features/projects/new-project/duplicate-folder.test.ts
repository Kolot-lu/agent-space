import { expect, test } from "nsh/test";
import type { Project } from "../../../generated";
import { findProjectByRoot, normalizeProjectRoot } from "./duplicate-folder";

function project(root: string, name = "Demo"): Project {
  return {
    id: "11111111-1111-4111-8111-111111111111",
    name,
    root,
    icon: { kind: "monogram" },
    isolation: "in_place",
    created_at: 1,
    coordinator_can_edit_identity: true,
    repos: [],
  };
}

test("normalizeProjectRoot trims trailing slash only", () => {
  expect(normalizeProjectRoot("/Users/demo/shop-api/")).toBe(
    "/Users/demo/shop-api",
  );
  expect(normalizeProjectRoot("/Users/demo/shop-api")).toBe(
    "/Users/demo/shop-api",
  );
  expect(normalizeProjectRoot("/")).toBe("/");
  expect(normalizeProjectRoot("")).toBe("");
});

test("findProjectByRoot compares exactly after trim (case-sensitive)", () => {
  const projects = [
    project("/Users/demo/shop-api"),
    project("/Users/demo/Landing", "Landing"),
  ];
  expect(findProjectByRoot(projects, "/Users/demo/shop-api/")?.name).toBe(
    "Demo",
  );
  expect(findProjectByRoot(projects, "/Users/demo/shop-api")?.name).toBe(
    "Demo",
  );
  expect(findProjectByRoot(projects, "/Users/demo/SHOP-API")).toBeNull();
  expect(findProjectByRoot(projects, "/Users/demo/landing")).toBeNull();
});
