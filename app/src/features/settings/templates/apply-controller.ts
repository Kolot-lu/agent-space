import { signal } from "nsh";
import {
  applyTemplate,
  errorMessage,
  previewTemplate,
  type DaemonClient,
  type TemplateApplyReportDto,
  type TemplatePreviewDto,
} from "../../../api";
import type { Project, ProjectId } from "../../../generated";

export type ApplyPhase = "closed" | "preview" | "result";

export type ApplyController = ReturnType<typeof createApplyController>;

export type ApplyOptions = {
  readonly getClient: () => DaemonClient | null;
  readonly projects: () => readonly Project[];
  readonly currentProject: () => Project | null;
};

/** The Apply sheet: pick a project, read the dry run, apply, show the report. */
export function createApplyController(options: ApplyOptions) {
  const phase = signal<ApplyPhase>("closed");
  const templateId = signal<string | null>(null);
  const templateName = signal("");
  const projectId = signal<ProjectId | null>(null);
  const preview = signal<TemplatePreviewDto | null>(null);
  const report = signal<TemplateApplyReportDto | null>(null);
  const busy = signal(false);
  const error = signal<string | null>(null);
  let ticket = 0;

  const projectName = () =>
    options.projects().find((project) => project.id === projectId())?.name ?? "";

  async function loadPreview(): Promise<void> {
    const client = options.getClient();
    const id = templateId();
    const project = projectId();
    const mine = ++ticket;
    preview.set(null);
    error.set(null);
    if (client == null || id == null || project == null) {
      return;
    }
    busy.set(true);
    try {
      const next = await previewTemplate(client, id, project);
      if (mine === ticket) {
        preview.set(next);
      }
    } catch (caught) {
      if (mine === ticket) {
        error.set(errorMessage(caught));
      }
    } finally {
      if (mine === ticket) {
        busy.set(false);
      }
    }
  }

  async function open(id: string, name: string): Promise<void> {
    templateId.set(id);
    templateName.set(name);
    report.set(null);
    projectId.set(options.currentProject()?.id ?? options.projects()[0]?.id ?? null);
    phase.set("preview");
    if (projectId() == null) {
      error.set("Open a project first: a template is applied to one project.");
      return;
    }
    await loadPreview();
  }

  async function chooseProject(id: string): Promise<void> {
    projectId.set(id as ProjectId);
    await loadPreview();
  }

  async function apply(): Promise<void> {
    const client = options.getClient();
    const id = templateId();
    const project = projectId();
    if (client == null || id == null || project == null || busy()) {
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      report.set(await applyTemplate(client, id, project));
      phase.set("result");
    } catch (caught) {
      error.set(errorMessage(caught));
    } finally {
      busy.set(false);
    }
  }

  function close(): void {
    ticket += 1;
    busy.set(false);
    phase.set("closed");
  }

  return {
    phase, templateName, projectId, projectName, preview, report, busy, error,
    open, chooseProject, apply, close,
  };
}
