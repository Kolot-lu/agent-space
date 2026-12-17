import { join } from "path";
import os from "os";
import type { Agent, Project } from "../../generated";

const PROJECT = "11111111-1111-4111-8111-111111111111";
const SAMPLE_ROOT = join(os.homedir(), "code", "shop-api");

const EMPTY_USAGE = {
  input: 0,
  output: 0,
  cache_read: 0,
  cache_write: 0,
} as const;

/**
 * Fixture agents for headless workspace tests (coordinator + workers).
 */
export const SAMPLE_AGENTS: readonly Agent[] = [
  {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    project_id: PROJECT,
    name: "frontend",
    role: "frontend",
    kind: "worker",
    model: { provider: "cursor", model: "gpt-5" },
    permission_mode: "manual",
    status: { type: "waiting_permission" },
    token_usage: { ...EMPTY_USAGE },
  },
  {
    id: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    project_id: PROJECT,
    name: "coordinator",
    role: "coordinator",
    kind: "coordinator",
    model: { provider: "claude", model: "opus" },
    permission_mode: "manual",
    status: { type: "running" },
    token_usage: { ...EMPTY_USAGE },
  },
  {
    id: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
    project_id: PROJECT,
    name: "backend",
    role: "backend",
    kind: "worker",
    model: { provider: "claude", model: "sonnet" },
    permission_mode: "accept_edits",
    status: { type: "running" },
    token_usage: { ...EMPTY_USAGE },
  },
  {
    id: "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
    project_id: PROJECT,
    name: "tests",
    role: "tests",
    kind: "worker",
    model: { provider: "codex", model: "gpt-5-codex" },
    permission_mode: "auto",
    status: { type: "paused" },
    token_usage: { ...EMPTY_USAGE },
  },
];

export const SAMPLE_WORKSPACE_PROJECT: Project = {
  id: PROJECT,
  name: "shop-api",
  created_at: 1_700_000_000_000,
  root: SAMPLE_ROOT,
  description: "Orders, payments and inventory API for the web shop.",
  icon: { kind: "emoji", emoji: "🛒", color: "green" },
  isolation: "worktrees",
  coordinator_can_edit_identity: true,
  repos: [
    {
      id: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
      name: "main",
      path: SAMPLE_ROOT,
      default_branch: "main",
    },
  ],
};
