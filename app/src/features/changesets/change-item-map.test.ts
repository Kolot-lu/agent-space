import { expect, test } from "nsh/test";
import type { ChangeItemDto, ChangeKindDto, ItemStatusDto } from "../../generated";
import {
  mapChangeItem,
  pendingChangesLabel,
  pendingItemCount,
} from "./change-item-map";
import { SECRET_KEY_A, SECRET_VALUE_LEAK } from "./changeset-fixtures";

const KINDS: readonly ChangeKindDto[] = [
  {
    type: "propose_rule",
    input: {
      title: "Keep secrets out of git",
      body: "Never commit .env files.",
      scope: { type: "project" },
      tags: ["AGENTS.md"],
    },
  },
  {
    type: "set_role_model",
    role: "backend",
    choice: { provider: "claude", model: "sonnet" },
  },
  { type: "start_indexing" },
  {
    type: "import_secrets",
    repo: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
    relative: ".env",
    env: "default",
    items: [{ name: SECRET_KEY_A, description: SECRET_VALUE_LEAK }],
    delete_source: true,
  },
  {
    type: "set_autonomy",
    policy: { mode: "auto", max_consecutive_failures: 3, budget: {} },
  },
  {
    type: "add_mcp_server",
    input: {
      name: "github",
      transport: { type: "stdio", command: "npx", args: [], env: [] },
      roles: { type: "all" },
    },
  },
  { type: "set_mcp_server_enabled", name: "github", enabled: false },
  {
    type: "set_mcp_server_roles",
    name: "github",
    from: { type: "all" },
    roles: { type: "roles", roles: ["ui"] },
  },
  { type: "remove_mcp_server", name: "github" },
  {
    type: "add_skill",
    input: {
      name: "nsh",
      source: { type: "folder", path: "/skills/nsh" },
      roles: { type: "all" },
    },
  },
  {
    type: "set_skill_roles",
    name: "nsh",
    from: { type: "all" },
    roles: { type: "roles", roles: ["ui"] },
  },
  { type: "remove_skill", name: "nsh" },
  {
    type: "attach_skill",
    task: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    skill: "nsh",
  },
  {
    type: "set_secret_roles",
    secret: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    name: "API_TOKEN",
    from: { type: "all" },
    roles: { type: "roles", roles: ["core"] },
  },
  {
    type: "copy_attachment",
    attachment: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
    name: "pack.zip",
    repo: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
    target: "design/assets",
    overwrite: false,
  },
  {
    type: "copy_attachment",
    attachment: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
    name: "pack.zip",
    repo: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
    target: "design/assets",
    overwrite: true,
  },
  {
    type: "copy_attachment",
    attachment: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
    name: "pack.zip",
    repo: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
    target: ".github/hooks",
    overwrite: false,
  },
  {
    type: "set_repo_roles",
    repo: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
    name: "backend",
    roles: ["core"],
  },
  {
    type: "set_primary_repo",
    repo: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
    name: "frontend",
  },
];

const STATUSES: readonly ItemStatusDto[] = [
  "pending",
  "applied",
  "rejected",
  "failed",
  "undone",
];

test("every kind maps to a group, label and source", () => {
  expect(mapChangeItem(item(KINDS[0]!, "applied", true)).group).toBe("rules");
  expect(mapChangeItem(item(KINDS[1]!, "applied", true)).group).toBe("roles");
  expect(mapChangeItem(item(KINDS[2]!, "applied", false)).group).toBe(
    "indexing",
  );
  expect(mapChangeItem(item(KINDS[3]!, "pending", false)).group).toBe(
    "secrets",
  );
  expect(mapChangeItem(item(KINDS[4]!, "pending", false)).group).toBe(
    "autonomy",
  );
  expect(mapChangeItem(item(KINDS[5]!, "pending", false)).label).toBe(
    "Add MCP server github",
  );
  expect(mapChangeItem(item(KINDS[6]!, "applied", true)).label).toBe(
    "Disable MCP server github",
  );
  expect(mapChangeItem(item(KINDS[7]!, "applied", true)).label).toBe(
    "Set MCP server github roles",
  );
  expect(mapChangeItem(item(KINDS[8]!, "applied", true)).label).toBe(
    "Remove MCP server github",
  );
  expect(mapChangeItem(item(KINDS[9]!, "pending", false)).label).toBe(
    "Add skill nsh",
  );
  expect(mapChangeItem(item(KINDS[10]!, "applied", true)).label).toBe(
    "Set skill nsh roles",
  );
  expect(mapChangeItem(item(KINDS[11]!, "applied", true)).label).toBe(
    "Remove skill nsh",
  );
  expect(mapChangeItem(item(KINDS[12]!, "applied", true)).label).toBe(
    "Attach skill nsh",
  );
  expect(mapChangeItem(item(KINDS[13]!, "pending", false)).group).toBe(
    "secrets",
  );
  expect(mapChangeItem(item(KINDS[13]!, "pending", false)).label).toBe(
    "Allow core to use secret API_TOKEN",
  );
  expect(mapChangeItem(item(KINDS[14]!, "applied", false)).label).toBe(
    "Copy pack.zip into eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee/design/assets",
  );
  expect(mapChangeItem(item(KINDS[15]!, "pending", false)).label).toBe(
    "Copy pack.zip into eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee/design/assets (overwrites files)",
  );
  expect(mapChangeItem(item(KINDS[16]!, "pending", false)).label).toBe(
    "Copy pack.zip into eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee/.github/hooks (hidden folder)",
  );
  expect(mapChangeItem(item(KINDS[17]!, "applied", true)).label).toBe(
    "Set repo backend roles",
  );
  expect(mapChangeItem(item(KINDS[18]!, "pending", false)).label).toBe(
    "Set primary repo frontend",
  );
  expect(mapChangeItem(item(KINDS[0]!, "applied", true)).label).toBe(
    "Keep secrets out of git",
  );
});

test("kind times status sets badge and actions", () => {
  for (const kind of KINDS.filter((entry) => entry.type !== "import_secrets")) {
    for (const status of STATUSES) {
      const view = mapChangeItem(item(kind, status, status === "applied"));
      if (status === "pending") {
        expect(view.badge).toBe("Needs approval · sensitive");
        expect(view.actions).toEqual(["approve", "reject"]);
      } else if (status === "applied") {
        expect(view.actions.includes("undo")).toBe(true);
        expect(view.badge).toBe("Applied");
      } else if (status === "failed") {
        expect(view.actions).toEqual(["retry"]);
        expect(view.badge).toBe("Failed");
      } else if (status === "rejected") {
        expect(view.actions).toEqual([]);
        expect(view.badge).toBe("Rejected");
      } else {
        expect(view.actions).toEqual([]);
        expect(view.badge).toBe("Undone");
      }
    }
  }
});

test("applied without undo data hides Undo", () => {
  const view = mapChangeItem(item(KINDS[2]!, "applied", false));
  expect(view.badge).toBe("Applied");
  expect(view.actions).toEqual([]);
});

test("legacy import exposes key names and never a value", () => {
  const view = mapChangeItem(item(KINDS[3]!, "pending", false));
  expect(view.secretKeys).toEqual([SECRET_KEY_A]);
  expect(view.secretKeys.join(" ")).not.toContain(SECRET_VALUE_LEAK);
  expect(view.label).not.toContain(SECRET_VALUE_LEAK);
  expect(view.label).toBe(
    "Legacy .env import (no longer supported): 1 key from .env",
  );
});

test("legacy import can only be rejected while pending, undone once applied", () => {
  const legacy = KINDS[3]!;
  const pending = mapChangeItem(item(legacy, "pending", false));
  expect(pending.actions).toEqual(["reject"]);
  expect(pending.badge).toBe("No longer supported · reject it");
  expect(mapChangeItem(item(legacy, "failed", false)).actions).toEqual([]);
  expect(mapChangeItem(item(legacy, "applied", true)).actions).toEqual([
    "undo",
  ]);
});

test("pending count and badge copy", () => {
  expect(
    pendingItemCount([
      item(KINDS[0]!, "applied", true),
      item(KINDS[3]!, "pending", false),
      item(KINDS[4]!, "pending", false),
    ]),
  ).toBe(2);
  expect(pendingChangesLabel(2)).toBe("2 changes need approval");
  expect(pendingChangesLabel(1)).toBe("1 change needs approval");
});

const REPO = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee";

test("repo access item reads old → new and marks narrowing safe", () => {
  const widen = mapChangeItem(
    item({ type: "set_repo_access", repo: REPO, name: "backend", role: "coordinator", from: "read", access: "write" }, "pending", false),
  );
  expect(widen.label).toBe("Repo access · coordinator: write to backend (was read)");
  expect(widen.group).toBe("roles");
  expect(widen.badge).toBe("Needs approval · sensitive");
  const narrow = mapChangeItem(
    item({ type: "set_repo_access", repo: REPO, name: "backend", role: "coordinator", from: "write", access: "read" }, "applied", true),
  );
  expect(narrow.label).toBe("Repo access · coordinator: read backend (was write)");
  expect(narrow.badge).toBe("Applied · safe");
  expect(narrow.source).toBe("backend");
  const unknown = mapChangeItem(
    item({ type: "set_repo_access", repo: REPO, role: "tests", access: "none" }, "applied", true),
  );
  expect(unknown.label).toBe(`Repo access · tests: no access to ${REPO}`);
  expect(unknown.badge).toBe("Applied");
});

test("a repo access reset reads as a return to the default and names its access", () => {
  const reset = mapChangeItem(
    item({ type: "set_repo_access", repo: REPO, name: "backend", role: "coordinator", from: "read", access: "write", reset: true }, "pending", false),
  );
  expect(reset.label).toBe("Repo access · coordinator: reset backend to default, write (was read)");
  expect(reset.badge).toBe("Needs approval · sensitive");
});

test("project icon item gets its own group, a file-name label and the image path", () => {
  const view = mapChangeItem(
    item({ type: "set_project_icon", repo: REPO, relative: "assets/brand/logo.png" }, "applied", true),
  );
  expect(view.group).toBe("project");
  expect(view.groupLabel).toBe("Project icon");
  expect(view.label).toBe("Use logo.png as the project icon");
  expect(view.iconFile).toBe("assets/brand/logo.png");
  expect(view.badge).toBe("Applied");
  expect(view.badge).not.toContain("sensitive");
  expect(view.actions).toEqual(["undo"]);
});

test("plan import item shows counts, source files and the mismatch lines", () => {
  const view = mapChangeItem(
    item(
      {
        type: "import_plan",
        summary: {
          phases: 2,
          nodes: 5,
          tasks: 9,
          done: 4,
          in_progress: 1,
          files: ["docs/PLAN.md"],
          mismatches: [
            { title: "Storage", file: "docs/PLAN.md", line: 7, verdict: "marked_done_looks_missing" },
          ],
          more_mismatches: 2,
        },
      },
      "applied",
      true,
    ),
  );
  expect(view.group).toBe("plan");
  expect(view.groupLabel).toBe("Plan import");
  expect(view.label).toBe("Import plan: 2 phases, 5 nodes, 9 tasks (4 done, 1 in progress)");
  expect(view.source).toBe("docs/PLAN.md");
  expect(view.mismatches).toEqual([
    "Storage (docs/PLAN.md:7) — marked done, looks missing",
    "… 2 more",
  ]);
  expect(view.actions).toEqual(["undo"]);
});

function item(
  kind: ChangeKindDto,
  status: ItemStatusDto,
  hasUndo: boolean,
): ChangeItemDto {
  return {
    index: 0,
    kind,
    status,
    error: status === "failed" ? "boom" : null,
    has_undo: hasUndo,
  };
}
