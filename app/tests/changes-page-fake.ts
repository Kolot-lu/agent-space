import type { ChangeItemDto, ChangeKindDto, ChangesetDto, Command } from "../src/generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";

export const CP_PROJECT = SAMPLE_WORKSPACE_PROJECT.id;
export const CP_ONBOARD = "aaaaaaaa-aaaa-4aaa-8aaa-0000000000d1";
export const CP_ROLES = "aaaaaaaa-aaaa-4aaa-8aaa-0000000000d2";
export const CP_FAILED_REASON =
  "imported 1 of 2; 1 failed: REDIS_URL (the file has no value for this key now)";
const REPO = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee";
const COORD = SAMPLE_AGENTS.find((agent) => agent.kind === "coordinator")!;

function item(index: number, kind: ChangeKindDto, status: ChangeItemDto["status"], error: string | null = null): ChangeItemDto {
  return { index, kind, status, error, has_undo: status !== "pending" };
}

function access(index: number, role: string, level: "write" | "read"): ChangeItemDto {
  return item(index, { type: "set_repo_access", repo: REPO, name: "backend", role, from: "none", access: level }, "pending");
}

function sheet(id: string, reason: string, items: ChangeItemDto[]): ChangesetDto {
  return {
    id,
    project: CP_PROJECT,
    author: { type: "agent", agent: COORD.id },
    reason,
    created_at: 1_700_000_000_000,
    items,
  };
}

/** Open changesets: onboarding (failed import + pending import) and roles (repo access). */
export function changesPageSheets(withPending: boolean): ChangesetDto[] {
  if (!withPending) {
    return [];
  }
  const keys = ["DATABASE_URL", "REDIS_URL"].map((name) => ({ name, description: "" }));
  return [
    sheet(CP_ONBOARD, "Onboarding: secrets offered from the repos", [
      item(0, { type: "import_secrets", repo: REPO, relative: ".env", env: "default", items: keys, delete_source: false }, "failed", CP_FAILED_REASON),
      item(1, { type: "import_secrets", repo: REPO, relative: ".env.test", env: "test", items: keys, delete_source: false }, "pending"),
    ]),
    sheet(CP_ROLES, "Repository access for the new roles", [
      access(0, "backend-implementer", "write"),
      access(1, "reviewer", "read"),
      access(2, "area-planner", "read"),
    ]),
  ];
}

/** Answers changeset reads for the Changes page harness; null for everything else. */
export function answerChangesPage(command: Command, withPending: boolean): object | null {
  const sheets = changesPageSheets(withPending);
  if (command.type === "list_changesets") {
    return { type: "changesets", changesets: sheets };
  }
  if (command.type === "get_changeset") {
    return { type: "changeset", changeset: sheets.find((sheet) => sheet.id === command.id) };
  }
  return null;
}
