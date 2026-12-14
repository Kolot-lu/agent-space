import type { Project } from "../../generated";

/**
 * Fixture projects for headless UI tests (no daemon).
 */
export const SAMPLE_PROJECTS: readonly Project[] = [
  {
    id: "11111111-1111-4111-8111-111111111111",
    name: "shop-api",
    created_at: 1_700_000_000_000,
    root: "/Users/demo/shop-api",
    icon: { kind: "monogram" },
    isolation: "worktrees",
    coordinator_can_edit_identity: true,
    repos: [
      {
        id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        name: "main",
        path: "/Users/demo/shop-api",
        default_branch: "main",
      },
    ],
  },
  {
    id: "22222222-2222-4222-8222-222222222222",
    name: "landing",
    created_at: 1_700_100_000_000,
    root: "/Users/demo/landing",
    icon: { kind: "monogram" },
    isolation: "worktrees",
    coordinator_can_edit_identity: true,
    repos: [
      {
        id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        name: "main",
        path: "/Users/demo/landing",
        default_branch: "main",
      },
    ],
  },
  {
    id: "33333333-3333-4333-8333-333333333333",
    name: "kas",
    created_at: 1_700_200_000_000,
    root: "/Users/demo/kas",
    icon: { kind: "monogram" },
    isolation: "worktrees",
    coordinator_can_edit_identity: true,
    repos: [
      {
        id: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
        name: "main",
        path: "/Users/demo/kas",
        default_branch: "main",
      },
    ],
  },
];
