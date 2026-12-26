import type {
  ChangeItemDto,
  ChangesetDto,
  OnboardingFindingsDto,
} from "../../generated";
import {
  SAMPLE_AGENTS,
  SAMPLE_WORKSPACE_PROJECT,
} from "../workspace/sample-agents";
import { proposedSecretItem } from "./changeset-fixture-secret";

export const CHANGESET_PROJECT = SAMPLE_WORKSPACE_PROJECT;
export const REVIEW_CHANGESET_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa01";
export const OTHER_CHANGESET_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa02";
export const ONBOARD_CHANGESET_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa03";
export const HISTORY_PENDING_ID = "c1040001-0001-4001-8001-000000000004";
export const HISTORY_APPLIED_ID = "c1050001-0001-4001-8001-000000000005";
export const HISTORY_UNDONE_ID = "c1060001-0001-4001-8001-000000000006";
export const HISTORY_FAILED_ID = "c1070001-0001-4001-8001-000000000007";
export const HISTORY_WORKER_AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
export const HISTORY_COORDINATOR = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
/** Fixed clock for history time labels: 20 Dec 2026, 16:00 local. */
export const HISTORY_NOW_MS = new Date(2026, 11, 20, 16, 0, 0).getTime();
export const HISTORY_TODAY_MS = new Date(2026, 11, 20, 14, 30, 0).getTime();
/** "Last run" of the onboarding harness: two hours before {@link HISTORY_NOW_MS}. */
export const ONBOARD_RAN_AT_MS = new Date(2026, 11, 20, 14, 0, 0).getTime();
export const HISTORY_OLDER_MS = new Date(2026, 11, 9, 10, 0, 0).getTime();
export const SECRET_KEY_A = "DATABASE_URL";
export const SECRET_KEY_B = "API_TOKEN";
/** Must never appear in rendered UI. */
export const SECRET_VALUE_LEAK = "postgres://secret-value-must-not-render";

const REPO = CHANGESET_PROJECT.repos[0]!.id;

export function reviewChangeset(
  overrides: Partial<ChangesetDto> = {},
): ChangesetDto {
  return {
    id: REVIEW_CHANGESET_ID,
    project: CHANGESET_PROJECT.id,
    author: { type: "system" },
    reason: "onboarding started by you",
    created_at: 1_700_000_200_000,
    items: [...reviewItems(), legacyImportItem(3), proposedSecretItem(4, REPO)],
    ...overrides,
  };
}

/** Review items plus the icon an onboarding run sets (safe, so already applied). */
export function onboardItems(): ChangeItemDto[] {
  return [
    ...reviewItems(),
    {
      index: 3,
      kind: { type: "set_project_icon", repo: REPO, relative: "assets/logo.png" },
      status: "applied",
      error: null,
      has_undo: true,
    },
  ];
}

/** A `.env` import an older version proposed: it can only be rejected now. */
export function legacyImportItem(index: number): ChangeItemDto {
  return {
    index,
    kind: {
      type: "import_secrets",
      repo: REPO,
      relative: ".env",
      env: "default",
      items: [
        { name: SECRET_KEY_A, description: SECRET_VALUE_LEAK },
        { name: SECRET_KEY_B, description: "" },
      ],
      delete_source: false,
    },
    status: "pending",
    error: null,
    has_undo: false,
  };
}

export function reviewItems(): ChangeItemDto[] {
  return [
    {
      index: 0,
      kind: {
        type: "propose_rule",
        input: {
          title: "Keep secrets out of git",
          body: "Never commit .env files.",
          scope: { type: "project" },
          tags: ["AGENTS.md"],
        },
      },
      status: "applied",
      error: null,
      has_undo: true,
    },
    {
      index: 1,
      kind: {
        type: "set_autonomy",
        policy: { mode: "auto", max_consecutive_failures: 3, budget: {} },
      },
      status: "pending",
      error: null,
      has_undo: false,
    },
    {
      index: 2,
      kind: { type: "start_indexing" },
      status: "failed",
      error: "indexer unavailable",
      has_undo: false,
    },
  ];
}

export function pendingOnlyChangeset(
  id: string,
  pending: number,
): ChangesetDto {
  const items: ChangeItemDto[] = [];
  for (let index = 0; index < pending; index += 1) {
    items.push({
      index,
      kind: {
        type: "import_secrets",
        repo: REPO,
        relative: `.env.${index}`,
        env: "default",
        items: [{ name: `KEY_${index}`, description: "" }],
        delete_source: false,
      },
      status: "pending",
      error: null,
      has_undo: false,
    });
  }
  return {
    id,
    project: CHANGESET_PROJECT.id,
    author: { type: "agent", agent: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb" },
    reason: "coordinator proposal",
    created_at: 1_700_000_300_000,
    items,
  };
}

export function sampleFindings(
  id: string = ONBOARD_CHANGESET_ID,
): OnboardingFindingsDto {
  return {
    id,
    repos: [
      {
        repo: REPO,
        stack: [
          { kind: "rust", manifest: "Cargo.toml", name: "shop-api" },
          { kind: "node", manifest: "package.json", name: "web" },
        ],
        rule_files: [
          { path: "AGENTS.md", format: "agents_md" },
          { path: "CLAUDE.md", format: "claude_md" },
        ],
        env_files: [
          {
            path: ".env",
            env: "default",
            example: false,
            keys: [],
            empty_keys: [],
            skipped_lines: 0,
            offered: false,
            skip_reason: null,
          },
          {
            path: ".env.example",
            env: "default",
            example: true,
            keys: [],
            empty_keys: [],
            skipped_lines: 0,
            offered: false,
            skip_reason: null,
          },
        ],
        plan_files: [
          { path: "docs/plan.md", score: 80, headings: 4, checkboxes: 6 },
        ],
        icons: [
          { path: "assets/logo.png", format: "png", usable: true },
          { path: "public/favicon.svg", format: "svg", usable: false },
        ],
        truncated: false,
      },
    ],
  };
}

export { SAMPLE_AGENTS as HISTORY_AGENTS };

function historySheet(
  id: string,
  reason: string,
  author: ChangesetDto["author"],
  createdAt: number,
  items: ChangeItemDto[],
): ChangesetDto {
  return {
    id,
    project: CHANGESET_PROJECT.id,
    author,
    reason,
    created_at: createdAt,
    items,
  };
}

/** Newest-first fixtures: Pending, Applied, Undone, Failed. */
export function historyChangesets(): ChangesetDto[] {
  return [
    historySheet(
      HISTORY_PENDING_ID,
      "Import keys from .env",
      { type: "agent", agent: HISTORY_COORDINATOR },
      HISTORY_TODAY_MS,
      [legacyImportItem(0)],
    ),
    historySheet(
      HISTORY_APPLIED_ID,
      "Set backend model",
      { type: "user" },
      HISTORY_TODAY_MS - 60_000,
      [
        {
          index: 0,
          kind: {
            type: "set_role_model",
            role: "backend",
            choice: { provider: "claude", model: "sonnet" },
          },
          status: "applied",
          error: null,
          has_undo: true,
        },
      ],
    ),
    historySheet(
      HISTORY_UNDONE_ID,
      "Propose squash-merge rule",
      { type: "client", name: "Claude Desktop" },
      HISTORY_OLDER_MS,
      [
        {
          index: 0,
          kind: {
            type: "propose_rule",
            input: {
              title: "Squash-merge only",
              body: "Squash on merge.",
              scope: { type: "project" },
              tags: ["AGENTS.md"],
            },
          },
          status: "undone",
          error: null,
          has_undo: false,
        },
      ],
    ),
    historySheet(
      HISTORY_FAILED_ID,
      "Start code-map indexing",
      { type: "system" },
      HISTORY_OLDER_MS - 86_400_000,
      [
        {
          index: 0,
          kind: { type: "start_indexing" },
          status: "failed",
          error: "indexer unavailable",
          has_undo: false,
        },
      ],
    ),
  ];
}

/** A finished plan import with a few items whose status disagrees with the code. */
export function importReviewChangeset(): ChangesetDto {
  return reviewChangeset({
    author: { type: "agent", agent: "agent-1" },
    reason: "Import plan from files: 3 phases, 24 nodes, 120 tasks",
    items: [
      {
        index: 0,
        kind: {
          type: "import_plan",
          summary: {
            phases: 3,
            nodes: 24,
            tasks: 120,
            done: 71,
            in_progress: 4,
            files: ["docs/PLAN.md", "docs/PHASE-2.md"],
            mismatches: [
              {
                title: "Storage layer",
                file: "docs/PLAN.md",
                line: 14,
                verdict: "marked_done_looks_missing",
              },
              {
                title: "Search ranking",
                file: "docs/PHASE-2.md",
                line: 31,
                verdict: "marked_todo_looks_done",
              },
            ],
            more_mismatches: 3,
          },
        },
        status: "applied",
        error: null,
        has_undo: true,
      },
    ],
  });
}
