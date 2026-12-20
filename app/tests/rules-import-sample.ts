import type {
  RuleExportFile,
  RuleFileFormat,
  RuleImportCandidate,
  RuleImportPreview,
  RuleImportSource,
} from "../src/generated";
import { RULE_IDS } from "./rules-sample";

export const IMPORT_PATHS = {
  agents: "AGENTS.md",
  claude: "CLAUDE.md",
  cursorUi: ".cursor/rules/ui.mdc",
  cursorGit: ".cursor/rules/git.mdc",
} as const;

/** Tracked import sources used by the Rules harness. */
export function sampleImportSources(): RuleImportSource[] {
  return [
    { path: IMPORT_PATHS.agents, format: "agents_md", lines: 61 },
    { path: IMPORT_PATHS.claude, format: "claude_md", lines: 24 },
    { path: IMPORT_PATHS.cursorUi, format: "cursor_mdc", lines: 18 },
    { path: IMPORT_PATHS.cursorGit, format: "cursor_mdc", lines: 12 },
  ];
}

function candidate(
  partial: RuleImportCandidate,
): RuleImportCandidate {
  return partial;
}

function agentsCandidates(): RuleImportCandidate[] {
  return [
    candidate({
      title: "Edit only the paths your role owns",
      body: "Edit only the paths your role owns. Need something elsewhere → message the owner.",
      scope: { type: "project" },
      tags: ["code"],
      line: 8,
      issues: [],
    }),
    candidate({
      title: "Use thiserror in libraries, anyhow only in the daemon",
      body: "Use thiserror in libraries, anyhow only in the daemon.",
      scope: { type: "glob", value: "crates/**" },
      tags: ["code"],
      line: 14,
      issues: [
        {
          kind: "duplicate",
          other: RULE_IDS.thiserror,
          other_title: "Use thiserror in libraries, anyhow only in the daemon",
          similarity: 0.92,
        },
      ],
    }),
    candidate({
      title: "SQL only in kas-store",
      body: "SQL only in kas-store.",
      scope: { type: "glob", value: "crates/**" },
      tags: ["code"],
      line: 21,
      issues: [],
    }),
    candidate({
      title: "Keep merge commits on release branches",
      body: "Keep merge commits on release branches.",
      scope: { type: "project" },
      tags: ["git"],
      line: 28,
      issues: [
        {
          kind: "conflict",
          other: RULE_IDS.squash,
          other_title: "Squash-merge task branches into main",
          similarity: 0.41,
        },
      ],
    }),
  ];
}

function claudeCandidates(): RuleImportCandidate[] {
  return [
    candidate({
      title: "Frontend uses only primitives from app/src/ui/",
      body: "Frontend uses only primitives from app/src/ui/.",
      scope: { type: "role", value: "frontend" },
      tags: ["code"],
      line: 6,
      issues: [],
    }),
  ];
}

function cursorCandidates(path: string): RuleImportCandidate[] {
  if (path === IMPORT_PATHS.cursorGit) {
    return [
      candidate({
        title: "Don’t commit or push unless the task says so",
        body: "Don’t commit or push unless the task says so.",
        scope: { type: "project" },
        tags: ["git"],
        line: 5,
        issues: [
          {
            kind: "duplicate",
            other: RULE_IDS.commit,
            other_title: "Don’t commit or push unless the task says so",
            similarity: 0.99,
          },
        ],
      }),
    ];
  }
  return [
    candidate({
      title: "Screens compose the ui layer",
      body: "Screens compose the ui layer and never hard-code colors.",
      scope: { type: "glob", value: "app/**" },
      tags: ["code"],
      line: 7,
      issues: [],
    }),
  ];
}

/** Preview payload for one fake import path. */
export function sampleImportPreview(path: string): RuleImportPreview | null {
  if (path === IMPORT_PATHS.agents) {
    return {
      path,
      format: "agents_md",
      candidates: agentsCandidates(),
    };
  }
  if (path === IMPORT_PATHS.claude) {
    return {
      path,
      format: "claude_md",
      candidates: claudeCandidates(),
    };
  }
  if (path === IMPORT_PATHS.cursorUi || path === IMPORT_PATHS.cursorGit) {
    return {
      path,
      format: "cursor_mdc",
      candidates: cursorCandidates(path),
    };
  }
  return null;
}

/** Rendered export files for one format. */
export function sampleExportFiles(format: RuleFileFormat): RuleExportFile[] {
  if (format === "claude_md") {
    return [
      {
        path: "CLAUDE.md",
        content: "# Project rules\n\n## Whole project\n- Squash-merge task branches into main\n",
      },
    ];
  }
  if (format === "cursor_mdc") {
    return [
      {
        path: ".cursor/rules/project.mdc",
        content:
          "---\ndescription: Whole project\nalwaysApply: true\n---\n\n- Squash-merge task branches into main\n",
      },
    ];
  }
  return [
    {
      path: "AGENTS.md",
      content: "# Project rules\n\n## Whole project\n- Squash-merge task branches into main\n",
    },
  ];
}
