import { expect, test } from "nsh/test";
import { exchange, openedClient } from "./fake-client";
import {
  exportRules,
  importRules,
  listRuleImportSources,
  previewRuleImport,
} from "./rules-import";
import type { RuleInput, RuleView } from "../generated";
import { SAMPLE_PROJECT_ID } from "./sample-project";

const INPUT: RuleInput = {
  title: "Squash merges only",
  body: "Use squash merges",
  scope: { type: "project" },
  tags: ["git"],
};

const RULE: RuleView = {
  record_id: "55555555-5555-4555-8555-555555555555",
  title: "Squash merges only",
  body: "Use squash merges",
  tags: ["git"],
  status: "active",
  scope: { type: "project" },
  source: "import",
  proposed_by: { type: "user" },
  enforced_by: [],
  created_at: 0,
  updated_at: 0,
};

test("rule import and export commands send the protocol payloads", async () => {
  const { client, socket } = await openedClient();
  const sourcesPending = listRuleImportSources(client, SAMPLE_PROJECT_ID);
  const sourcesCommand = await exchange(socket, sourcesPending, {
    status: "success",
    output: {
      type: "rule_import_sources",
      sources: [{ path: "AGENTS.md", format: "agents_md", lines: 4 }],
    },
  });
  expect(sourcesCommand).toEqual({
    type: "list_rule_import_sources",
    project_id: SAMPLE_PROJECT_ID,
  });

  const previewPending = previewRuleImport(client, SAMPLE_PROJECT_ID, "AGENTS.md");
  const previewCommand = await exchange(socket, previewPending, {
    status: "success",
    output: {
      type: "rule_import_preview",
      preview: {
        path: "AGENTS.md",
        format: "agents_md",
        candidates: [
          {
            title: "Squash merges only",
            body: "Use squash merges",
            scope: { type: "project" },
            tags: ["git"],
            line: 3,
            issues: [],
          },
        ],
      },
    },
  });
  expect(previewCommand).toEqual({
    type: "preview_rule_import",
    project_id: SAMPLE_PROJECT_ID,
    path: "AGENTS.md",
  });

  const importPending = importRules(client, SAMPLE_PROJECT_ID, [INPUT]);
  const importCommand = await exchange(socket, importPending, {
    status: "success",
    output: { type: "rules", rules: [RULE] },
  });
  expect(importCommand).toEqual({
    type: "import_rules",
    project_id: SAMPLE_PROJECT_ID,
    rules: [INPUT],
  });

  const exportPending = exportRules(client, SAMPLE_PROJECT_ID, "agents_md");
  const exportCommand = await exchange(socket, exportPending, {
    status: "success",
    output: {
      type: "rule_export",
      files: [{ path: "AGENTS.md", content: "# Project rules\n" }],
    },
  });
  expect(exportCommand).toEqual({
    type: "export_rules",
    project_id: SAMPLE_PROJECT_ID,
    format: "agents_md",
  });
});
