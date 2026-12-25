import type {
  Agent,
  ChangesetDto,
  EnvFindingDto,
  Project,
  RepoStatusDto,
  RoleModelViewDto,
  SecretDto,
  SecretUseDto,
} from "../../generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../workspace/sample-agents";

export const BACKEND_REPO = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1";
export const FRONTEND_REPO = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa2";
export const DATABASE_SECRET = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb1";
export const STRIPE_SECRET = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb2";
export const API_SECRET = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb3";
export const GRANT_CHANGESET = "cccccccc-cccc-4ccc-8ccc-cccccccccc16";
export const NOW_MS = 1_700_000_240_000;

const ROOT = SAMPLE_WORKSPACE_PROJECT.root;

/** Two-repo shop-api project used by Repositories and Secrets tests. */
export const SHOP_PROJECT: Project = {
  ...SAMPLE_WORKSPACE_PROJECT,
  repos: [
    {
      id: BACKEND_REPO,
      name: "backend",
      path: `${ROOT}/backend`,
      default_branch: "main",
      roles: ["backend", "tests"],
      readers: ["coordinator"],
      primary: true,
      remote: "github.com/acme/shop-api-backend",
      merge_checks: [{ name: "fmt", argv: ["cargo", "fmt", "--all"] }],
    },
    {
      id: FRONTEND_REPO,
      name: "frontend",
      path: `${ROOT}/frontend`,
      default_branch: "main",
      roles: ["frontend", "tests"],
      readers: ["coordinator"],
      primary: false,
      remote: "github.com/acme/shop-web",
    },
  ],
};

export const SHOP_AGENTS: Agent[] = SAMPLE_AGENTS.map((agent) => ({
  ...agent,
}));

export const SHOP_ROLES: RoleModelViewDto[] = [
  "coordinator",
  "backend",
  "frontend",
  "tests",
].map((role) => ({
  role,
  choice: { provider: "claude", model: "sonnet" },
  source: "default",
}));

export function shopStatuses(busy = false): RepoStatusDto[] {
  return [
    { repo: BACKEND_REPO, dirty_files: 0, ahead: 0, behind: 0 },
    busy
      ? { repo: FRONTEND_REPO, dirty_files: 3, ahead: 2, behind: 0 }
      : { repo: FRONTEND_REPO, dirty_files: 0, ahead: 0, behind: 2 },
  ];
}

export function shopSecrets(): SecretDto[] {
  return [
    secret(DATABASE_SECRET, "DATABASE_URL", "Postgres for integration tests", {
      kind: "repo",
      repo: BACKEND_REPO,
    }, "test", { type: "roles", roles: ["backend", "tests"] }, "backend/.env.test"),
    secret(STRIPE_SECRET, "STRIPE_KEY", "Stripe test-mode secret key", {
      kind: "repo",
      repo: BACKEND_REPO,
    }, "dev", { type: "roles", roles: [] }, "backend/.env"),
    secret(API_SECRET, "NEXT_PUBLIC_API_URL", "API base URL for the dev server", {
      kind: "repo",
      repo: FRONTEND_REPO,
    }, "dev", { type: "all" }, "frontend/.env.local"),
  ];
}

export function shopUses(): SecretUseDto[] {
  return [
    {
      secret: DATABASE_SECRET,
      secret_name: "DATABASE_URL",
      agent: SHOP_AGENTS.find((agent) => agent.name === "backend")?.id ?? null,
      agent_name: "backend",
      command: "cargo test -p orders",
      at: NOW_MS - 4 * 60_000,
      task: "Orders integration",
      outcome: "injected",
    },
    {
      secret: STRIPE_SECRET,
      secret_name: "STRIPE_KEY",
      agent: SHOP_AGENTS.find((agent) => agent.name === "backend")?.id ?? null,
      agent_name: "backend",
      command: "cargo test -p payments",
      at: NOW_MS - 60_000,
      task: "Payments webhook",
      outcome: "waiting_for_user",
    },
    {
      secret: API_SECRET,
      secret_name: "NEXT_PUBLIC_API_URL",
      agent: SHOP_AGENTS.find((agent) => agent.name === "frontend")?.id ?? null,
      agent_name: "frontend",
      command: "pnpm test:e2e",
      at: NOW_MS - 18 * 60_000,
      outcome: "injected",
    },
  ];
}

export function shopFindings(): EnvFindingDto[] {
  return [
    {
      repo: BACKEND_REPO,
      relative: ".env",
      env: "dev",
      tracked: false,
      example: false,
      skipped_lines: 0,
      keys: [
        { name: "STRIPE_KEY", valid_name: true, imported: true },
        { name: "REDIS_URL", valid_name: true, imported: false },
        { name: "LOG_LEVEL", valid_name: false, imported: false },
      ],
    },
    {
      repo: FRONTEND_REPO,
      relative: ".env.local",
      env: "dev",
      tracked: false,
      example: false,
      skipped_lines: 0,
      keys: [
        { name: "NEXT_PUBLIC_API_URL", valid_name: true, imported: true },
        { name: "SENTRY_AUTH_TOKEN", valid_name: true, imported: false },
      ],
    },
  ];
}

export function shopGrant(): ChangesetDto {
  const backend = SHOP_AGENTS.find((agent) => agent.name === "backend");
  return {
    id: GRANT_CHANGESET,
    project: SHOP_PROJECT.id,
    author: { type: "agent", agent: backend?.id ?? "" },
    reason: "Payments webhook · for cargo test -p payments",
    created_at: NOW_MS - 60_000,
    items: [
      {
        index: 0,
        status: "pending",
        error: null,
        has_undo: false,
        kind: {
          type: "set_secret_roles",
          secret: STRIPE_SECRET,
          name: "STRIPE_KEY",
          roles: { type: "roles", roles: ["backend"] },
        },
      },
    ],
  };
}

function secret(
  id: string,
  name: string,
  description: string,
  scope: SecretDto["scope"],
  env: string,
  roles: SecretDto["roles"],
  source: string,
): SecretDto {
  return {
    id,
    project: SHOP_PROJECT.id,
    name,
    description,
    scope,
    env,
    roles,
    created_at: NOW_MS - 86_400_000,
    updated_at: NOW_MS - 3_600_000,
    source,
  };
}
