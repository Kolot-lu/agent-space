import type {
  ProjectId,
  RuleExportFile,
  RuleFileFormat,
  RuleImportPreview,
  RuleImportSource,
  RuleInput,
  RuleView,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type {
  RuleExportFile,
  RuleFileFormat,
  RuleImportPreview,
  RuleImportSource,
};

/** Lists tracked rule files the user can import (`list_rule_import_sources`). */
export async function listRuleImportSources(
  client: DaemonClient,
  projectId: ProjectId,
): Promise<RuleImportSource[]> {
  const outcome = await client.request({
    type: "list_rule_import_sources",
    project_id: projectId,
  });
  return expectOutput(outcome, "rule_import_sources", "list_rule_import_sources")
    .sources;
}

/** Splits one import source into candidates (`preview_rule_import`). */
export async function previewRuleImport(
  client: DaemonClient,
  projectId: ProjectId,
  path: string,
): Promise<RuleImportPreview> {
  const outcome = await client.request({
    type: "preview_rule_import",
    project_id: projectId,
    path,
  });
  return expectOutput(outcome, "rule_import_preview", "preview_rule_import")
    .preview;
}

/** Stores chosen candidates as Active imported rules (`import_rules`). */
export async function importRules(
  client: DaemonClient,
  projectId: ProjectId,
  rules: readonly RuleInput[],
): Promise<RuleView[]> {
  const outcome = await client.request({
    type: "import_rules",
    project_id: projectId,
    rules: [...rules],
  });
  return expectOutput(outcome, "rules", "import_rules").rules;
}

/** Renders Active rules in `format` (`export_rules`). */
export async function exportRules(
  client: DaemonClient,
  projectId: ProjectId,
  format: RuleFileFormat,
): Promise<RuleExportFile[]> {
  const outcome = await client.request({
    type: "export_rules",
    project_id: projectId,
    format,
  });
  return expectOutput(outcome, "rule_export", "export_rules").files;
}
