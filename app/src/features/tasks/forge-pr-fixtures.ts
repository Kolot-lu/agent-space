import { REVIEWER_POLICY_OFF } from "../reviewer/reviewer-fixtures";
import type {
  Command,
  ForgeLinkDto,
  ForgeRepoDto,
  ForgeSettingsDto,
  ForgeViewDto,
  Task,
} from "../../generated";
import { BACKEND_REPO, FRONTEND_REPO, SHOP_PROJECT } from "../repositories/sample-fixtures";
import type { FakeReply } from "../tooling/tooling-fake";

export const PR_TASK = "dddddddd-dddd-4ddd-8ddd-ddddddddddd1";
export const FIX_TASK = "dddddddd-dddd-4ddd-8ddd-ddddddddddd2";
export const PLAIN_TASK = "dddddddd-dddd-4ddd-8ddd-ddddddddddd3";
export const PR_LINK = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee1";
const THREAD_LINK = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee2";

const SETTINGS: ForgeSettingsDto = {
  connection: {
    kind: "github",
    api_base: "https://api.github.com",
    token: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb3",
    account: "acme",
  },
  repos: [],
  import_label: "kas",
  pr_on_approve: true,
  comments_to_fix_tasks: true,
  merge: { require_ci_green: true, delete_branch_after_merge: true },
};

const REPOS: ForgeRepoDto[] = [
  { repo: BACKEND_REPO, repo_name: "backend", slug: "acme/shop-api-backend", mapped_from: "remote" },
  { repo: FRONTEND_REPO, repo_name: "frontend", slug: "acme/shop-web", mapped_from: "remote" },
];

function link(partial: Partial<ForgeLinkDto> & Pick<ForgeLinkDto, "id" | "task" | "kind">): ForgeLinkDto {
  return {
    project: SHOP_PROJECT.id,
    repo: BACKEND_REPO,
    number: 42,
    url: "https://github.com/acme/shop-api-backend/pull/42",
    state: "open",
    ci: { type: "success" },
    synced_at: 1_700_000_000_000,
    ...partial,
  };
}

/** The Review task's pull request, plus one open review thread behind a fix task. */
export function prLinks(overrides: Partial<ForgeLinkDto> = {}): ForgeLinkDto[] {
  return [
    link({
      id: PR_LINK,
      task: PR_TASK,
      kind: { type: "pull_request", branch: "kas/backend/catalog", head_sha: "abc123" },
      ...overrides,
    }),
    link({
      id: THREAD_LINK,
      task: FIX_TASK,
      kind: { type: "thread", pr: 42, thread_id: "t1" },
    }),
  ];
}

export function forgeView(links: ForgeLinkDto[]): ForgeViewDto {
  return { settings: SETTINGS, repos: REPOS, links };
}

function task(id: string, title: string, status: Task["status"]): Task {
  return {
    id,
    project_id: SHOP_PROJECT.id,
    title,
    spec: { description: "", steps: [], files: ["backend:src/catalog.rs"], acceptance: [] },
    role: "backend",
    status,
    assignee: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    depends_on: [],
    active_ms: 0,
  };
}

export const FORGE_TASKS: Task[] = [
  task(PR_TASK, "Catalog search", { type: "review" }),
  task(FIX_TASK, "Fix: review comment on money rounding", { type: "todo" }),
  task(PLAIN_TASK, "Cart page", { type: "in_progress" }),
];

/** Answers for the tasks screen with a connected forge. */
export function forgeAnswer(command: Command, links: () => ForgeLinkDto[]): FakeReply {
  switch (command.type) {
    case "get_forge":
      return { type: "forge", view: forgeView(links()) };
    case "get_merge_queue":
      return { type: "merge_queue", entries: [] };
    case "get_overlaps":
      return { type: "overlaps", overlaps: [] };
    case "sync_forge_now":
      return { type: "done" };
    case "get_reviewer_policy":
      return { type: "reviewer_policy", policy: REVIEWER_POLICY_OFF };
    case "list_task_reviews":
      return { type: "task_reviews", reviews: [] };
    case "get_task_review":
      return {
        type: "task_review",
        review: {
          task: FORGE_TASKS[0]!,
          agent: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          target: {
            type: "worktrees",
            repos: [
              {
                repo: BACKEND_REPO,
                repo_name: "backend",
                review: {
                  branch: "kas/backend/catalog",
                  target: "main",
                  commits_ahead: 3,
                  files: [],
                  uncommitted_files: 0,
                  conflicts: [],
                },
              },
            ],
          },
        },
      };
    default:
      return { fail: "not available in this harness" };
  }
}
