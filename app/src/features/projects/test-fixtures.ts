import type { FolderScan, Project } from "../../generated";
import { wait } from "../../api/fake-client";

export const DEMO_PROJECT_ID = "11111111-1111-4111-8111-111111111111";
export const DEMO_REPO_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

/** Shared demo project for create-project sheet tests. */
export function demoProject(overrides: Partial<Project> = {}): Project {
  return {
    id: DEMO_PROJECT_ID,
    name: "demo",
    created_at: 1,
    root: "/tmp/demo",
    icon: { kind: "monogram" },
    isolation: "in_place",
    coordinator_can_edit_identity: true,
    repos: [
      {
        id: DEMO_REPO_ID,
        name: "demo",
        path: "/tmp/demo",
        default_branch: "main",
      },
    ],
    ...overrides,
  };
}

/** Git folder scan for `/tmp/demo`. */
export function demoGitScan(overrides: Partial<FolderScan> = {}): FolderScan {
  return {
    root: "/tmp/demo",
    root_is_repo: true,
    repos: [{ path: "/tmp/demo", has_commits: true, default_branch: "main" }],
    has_other_files: false,
    ...overrides,
  };
}

export { wait };
