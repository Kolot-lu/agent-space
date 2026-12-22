import type {
  ForgeKindDto,
  ForgeLinkDto,
  ForgeSettingsDto,
  ForgeViewDto,
  SecretDto,
  Task,
} from "../../../generated";
import {
  BACKEND_REPO,
  FRONTEND_REPO,
  SHOP_PROJECT,
  shopSecrets,
} from "../../repositories/sample-fixtures";

export const FORGE_PROJECT = SHOP_PROJECT;
export const GITHUB_SECRET = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbb10";
export const GITLAB_SECRET = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbb11";
const TASK_CATALOG = "dddddddd-dddd-4ddd-8ddd-dddddddddd01";
const TASK_CART = "dddddddd-dddd-4ddd-8ddd-dddddddddd02";
const TASK_REVIEW = "dddddddd-dddd-4ddd-8ddd-dddddddddd03";
const TASK_FIX = "dddddddd-dddd-4ddd-8ddd-dddddddddd04";

/** Stored secrets: the shop ones plus the forge tokens. */
export function forgeSecrets(): SecretDto[] {
  const base = shopSecrets();
  const template = base[0]!;
  return [
    ...base,
    { ...template, id: GITHUB_SECRET, name: "GITHUB_TOKEN", scope: { kind: "project" } },
    { ...template, id: GITLAB_SECRET, name: "GITLAB_TOKEN", scope: { kind: "project" } },
  ];
}

function task(id: string, title: string, done: boolean): Task {
  return {
    id,
    project_id: SHOP_PROJECT.id,
    title,
    spec: { description: "", steps: [], files: [], acceptance: [] },
    role: "backend",
    status: { type: done ? "done" : "review" },
    depends_on: [],
    active_ms: 0,
  };
}

export const SHOP_TASKS: Task[] = [
  task(TASK_CATALOG, "Catalog search", false),
  task(TASK_CART, "Cart page", true),
  task(TASK_REVIEW, "Review comment on money rounding", false),
  task(TASK_FIX, "Fix: money rounding", false),
];

/** Settings of a project with no forge connection. */
export const DISCONNECTED: ForgeSettingsDto = {
  repos: [],
  pr_on_approve: true,
  comments_to_fix_tasks: true,
  merge: { require_ci_green: true, delete_branch_after_merge: true },
};

export function connectedSettings(kind: ForgeKindDto = "github"): ForgeSettingsDto {
  return {
    ...DISCONNECTED,
    connection: {
      kind,
      api_base:
        kind === "github" ? "https://api.github.com" : "https://gitlab.com/api/v4",
      token: kind === "github" ? GITHUB_SECRET : GITLAB_SECRET,
      account: "acme",
    },
    import_label: "kas",
  };
}

type PrSeed = [string, string, ForgeLinkDto["state"], ForgeLinkDto["ci"]];

const PRS: Record<number, PrSeed> = {
  42: [TASK_CATALOG, BACKEND_REPO, "open", { type: "success" }],
  41: [TASK_CART, FRONTEND_REPO, "merged", { type: "success" }],
  38: [TASK_REVIEW, BACKEND_REPO, "open", { type: "failure", checks: ["unit"] }],
};

export function prLink(number: number): ForgeLinkDto {
  const [task, repo, state, ci] = PRS[number]!;
  return {
    id: `eeeeeeee-eeee-4eee-8eee-eeeeeeeeee${number}`,
    project: SHOP_PROJECT.id,
    task,
    repo,
    kind: { type: "pull_request", branch: `kas/w/pr-${number}`, head_sha: "abc123" },
    number,
    url: `https://github.com/acme/shop-api-backend/pull/${number}`,
    state,
    ci,
    synced_at: number * 1000,
  };
}

export function shopView(connected = true): ForgeViewDto {
  const fix: ForgeLinkDto = {
    ...prLink(38),
    id: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeee99",
    task: TASK_FIX,
    kind: { type: "ci_failure", pr: 38, head_sha: "abc123" },
    synced_at: 1,
  };
  return {
    settings: connected ? connectedSettings() : DISCONNECTED,
    repos: [
      { repo: BACKEND_REPO, repo_name: "backend", slug: "acme/shop-api-backend", mapped_from: "remote" },
      { repo: FRONTEND_REPO, repo_name: "frontend", slug: "acme/shop-web", mapped_from: "remote" },
    ],
    links: connected ? [prLink(38), prLink(41), prLink(42), fix] : [],
  };
}
