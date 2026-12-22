import type {
  Command,
  CommandOutput,
  TemplateChangeDto,
  TemplateDto,
  TemplateSummaryDto,
} from "../../../generated";

function summary(
  id: string,
  name: string,
  description: string,
  origin: TemplateSummaryDto["origin"],
  counts: readonly [number, number, number, number],
): TemplateSummaryDto {
  return {
    id,
    name,
    description,
    origin,
    counts: { roles: counts[0], rules: counts[1], mcp_servers: counts[2], skills: counts[3], autonomy: true },
  };
}

export const STARTER_RUST = summary(
  "starter-rust",
  "Rust service (axum + Postgres)",
  "One repo, backend and tests: sqlx migrations, contract tests and a coordinator that works in small steps.",
  { type: "starter" },
  [3, 7, 1, 1],
);
export const STARTER_NEXT = summary(
  "starter-next",
  "Next.js app",
  "Frontend and end-to-end tests with Playwright, plus a rule set that keeps the UI on the design system.",
  { type: "starter" },
  [3, 5, 2, 1],
);
export const IMPORTED_STANDARDS = summary(
  "imported-standards",
  "team/backend-standards",
  "Team rules and skills from example.invalid/team/agent-templates.",
  { type: "git", url: "https://example.invalid/team/agent-templates.git" },
  [2, 5, 0, 3],
);

export const SAMPLE_SUMMARIES: readonly TemplateSummaryDto[] = [STARTER_RUST, STARTER_NEXT, IMPORTED_STANDARDS];

const RULES = [
  "Run cargo test -p <crate> before completing a task",
  "SQL only in the store crate",
  "Library errors use thiserror, binaries use anyhow",
  "No unwrap() or expect() outside tests",
  "Every migration is additive and reversible in one release",
  "Every API change ships with a contract test",
  "Tests run before a task is marked done",
];

/** Full contents for a summary, in the shape the daemon returns. */
export function sampleDetail(item: TemplateSummaryDto): TemplateDto {
  return {
    summary: item,
    roles: [
      { name: "coordinator", provider: "claude", model: "opus" },
      { name: "backend", provider: "claude", model: "sonnet" },
      { name: "tests", provider: "claude", model: "haiku" },
    ].slice(0, item.counts.roles),
    rules: RULES.slice(0, item.counts.rules).map((title) => ({ title, scope: "project" })),
    mcp_servers: [
      { name: "postgres", kind: "stdio", target: "postgres-mcp", secrets: ["DATABASE_URL"] },
      { name: "playwright", kind: "stdio", target: "playwright-mcp", secrets: [] },
    ].slice(0, item.counts.mcp_servers),
    skills: ["rust-conventions", "sqlx-migrations", "contract-tests"]
      .slice(0, item.counts.skills)
      .map((name) => ({ name, files: 2 })),
  };
}

export const SAMPLE_CHANGES: readonly TemplateChangeDto[] = [
  { op: "add", kind: "role", label: "Role backend · Claude sonnet", note: "" },
  { op: "add", kind: "rule", label: "5 rules", note: "2 duplicates skipped" },
  { op: "add", kind: "mcp_server", label: "MCP server postgres", note: "" },
  { op: "keep", kind: "role", label: "Role tests: Claude haiku → keep current", note: "conflict, current kept" },
  { op: "same", kind: "role", label: "Role coordinator · Claude opus", note: "already present" },
  { op: "same", kind: "skill", label: "Skill rust-conventions", note: "already present" },
];

/** Answers every template command; imports and removals change what `list_templates` returns. */
export function createTemplatesDaemon(): (command: Command) => CommandOutput {
  let imported: TemplateSummaryDto[] = [IMPORTED_STANDARDS];
  const starters = SAMPLE_SUMMARIES.filter((item) => item.origin.type === "starter");
  const all = () => [...starters, ...imported];
  return (command) => {
    switch (command.type) {
      case "list_templates":
        return { type: "templates", templates: all() };
      case "get_template": {
        const found = all().find((item) => item.id === command.template) ?? starters[0]!;
        return { type: "template", template: sampleDetail(found) };
      }
      case "import_template": {
        const added = summary(
          "imported-new",
          "Imported setup",
          "Imported from a file.",
          command.source.type === "git"
            ? { type: "git", url: command.source.url }
            : { type: "file", path: command.source.path },
          [1, 2, 0, 0],
        );
        imported = [...imported, added];
        return { type: "template_imported", template: added };
      }
      case "remove_template":
        imported = imported.filter((item) => item.id !== command.template);
        return { type: "done" };
      case "preview_template":
        return {
          type: "template_preview",
          preview: { changes: [...SAMPLE_CHANGES], added: 3, skipped: 3, missing_secrets: ["DATABASE_URL"] },
        };
      case "apply_template":
        return {
          type: "template_applied",
          report: {
            project: command.project,
            applied: 2,
            pending: 1,
            skipped: 3,
            failed: [],
            missing_secrets: ["DATABASE_URL"],
          },
        };
      case "export_project_template":
        return { type: "template_exported", path: command.path };
      default:
        return { type: "done" };
    }
  };
}
