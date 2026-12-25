import { expect, test } from "nsh/test";
import type { Project, ProjectId } from "../../generated";
import { createRecentProjects } from "./recent-projects";
import { sidebarProjects } from "./sidebar-projects";

const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

function project(id: string, createdAt: number): Project {
  return {
    id: id as ProjectId,
    name: id,
    created_at: createdAt,
    root: `/work/${id}`,
    icon: { kind: "monogram" },
    isolation: "worktrees",
    coordinator_can_edit_identity: true,
    repos: [],
  };
}

const ALL = [project("a", 1), project("b", 2), project("c", 3), project("d", 4), project("e", 5)];
const ids = (list: readonly Project[]): string[] => list.map((p) => p.id);

test("at most three projects, newest first when nothing was opened", () => {
  expect(ids(sidebarProjects(ALL, null, []))).toEqual(["e", "d", "c"]);
});

test("the open project comes first, then the most recently opened", () => {
  const recent = ["b", "a", "c"] as ProjectId[];
  expect(ids(sidebarProjects(ALL, "a" as ProjectId, recent))).toEqual(["a", "b", "c"]);
});

test("recent ids of removed projects are skipped", () => {
  const recent = ["gone", "d"] as ProjectId[];
  expect(ids(sidebarProjects(ALL, null, recent))).toEqual(["d", "e", "c"]);
});

test("fewer projects than the limit are all listed", () => {
  expect(ids(sidebarProjects(ALL.slice(0, 2), null, []))).toEqual(["b", "a"]);
});

test("recent projects keep the last opened first and survive a restart", async () => {
  const store = new Map<string, string>();
  const storage = {
    getItem: async (key: string) => store.get(key) ?? null,
    setItem: async (key: string, value: string) => void store.set(key, value),
  };
  const first = createRecentProjects(storage);
  await flush();
  first.touch("a" as ProjectId);
  first.touch("b" as ProjectId);
  first.touch("a" as ProjectId);
  expect(first.ids()).toEqual(["a", "b"]);
  await flush();
  const second = createRecentProjects(storage);
  await flush();
  expect(second.ids()).toEqual(["a", "b"]);
});
