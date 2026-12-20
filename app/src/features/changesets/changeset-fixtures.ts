import type {
  ChangeItemDto,
  ChangesetDto,
  OnboardingFindingsDto,
} from "../../generated";
import { SAMPLE_WORKSPACE_PROJECT } from "../workspace/sample-agents";

export const CHANGESET_PROJECT = SAMPLE_WORKSPACE_PROJECT;
export const REVIEW_CHANGESET_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa01";
export const OTHER_CHANGESET_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa02";
export const ONBOARD_CHANGESET_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaa03";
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
    items: reviewItems(),
    ...overrides,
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
            keys: [SECRET_KEY_A, SECRET_KEY_B],
            skipped_lines: 0,
          },
        ],
        plan_files: [
          { path: "docs/plan.md", score: 80, headings: 4, checkboxes: 6 },
        ],
        truncated: false,
      },
    ],
  };
}
