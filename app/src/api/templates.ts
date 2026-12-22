import type {
  ProjectId,
  TemplateApplyReportDto,
  TemplateDto,
  TemplatePreviewDto,
  TemplateSourceDto,
  TemplateSummaryDto,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type {
  TemplateApplyReportDto,
  TemplateDto,
  TemplatePreviewDto,
  TemplateSourceDto,
  TemplateSummaryDto,
};

/** Starter and imported templates, newest imports last. */
export async function listTemplates(
  client: DaemonClient,
): Promise<readonly TemplateSummaryDto[]> {
  const outcome = await client.request({ type: "list_templates" });
  return expectOutput(outcome, "templates", "list_templates").templates;
}

/** Full contents of one template (roles, rules, MCP servers, skills). */
export async function getTemplate(
  client: DaemonClient,
  template: string,
): Promise<TemplateDto> {
  const outcome = await client.request({ type: "get_template", template });
  return expectOutput(outcome, "template", "get_template").template;
}

/** Reads a template from a file or git repository on the daemon machine. */
export async function importTemplate(
  client: DaemonClient,
  source: TemplateSourceDto,
): Promise<TemplateSummaryDto> {
  const outcome = await client.request({ type: "import_template", source });
  return expectOutput(outcome, "template_imported", "import_template").template;
}

/** Writes the project's setup to a template file on the daemon machine; returns the path. */
export async function exportProjectTemplate(
  client: DaemonClient,
  input: {
    readonly project: ProjectId;
    readonly name: string;
    readonly description: string;
    readonly path: string;
  },
): Promise<string> {
  const outcome = await client.request({ type: "export_project_template", ...input });
  return expectOutput(outcome, "template_exported", "export_project_template").path;
}

/** Dry run: what applying the template would add, change or skip. */
export async function previewTemplate(
  client: DaemonClient,
  template: string,
  project: ProjectId,
): Promise<TemplatePreviewDto> {
  const outcome = await client.request({ type: "preview_template", template, project });
  return expectOutput(outcome, "template_preview", "preview_template").preview;
}

/** Applies the template to the project as one changeset. */
export async function applyTemplate(
  client: DaemonClient,
  template: string,
  project: ProjectId,
): Promise<TemplateApplyReportDto> {
  const outcome = await client.request({ type: "apply_template", template, project });
  return expectOutput(outcome, "template_applied", "apply_template").report;
}

/** Removes an imported template. */
export async function removeTemplate(
  client: DaemonClient,
  template: string,
): Promise<void> {
  const outcome = await client.request({ type: "remove_template", template });
  expectOutput(outcome, "done", "remove_template");
}
