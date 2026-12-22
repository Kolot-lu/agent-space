import { Clipboard, signal } from "nsh";
import { errorMessage, exportProjectTemplate, type DaemonClient } from "../../../api";
import type { Project } from "../../../generated";
import { joinPath } from "../data/archive-format";

export type TemplateExportController = ReturnType<typeof createTemplateExportController>;

export type TemplateExportOptions = {
  readonly getClient: () => DaemonClient | null;
  readonly currentProject: () => Project | null;
  readonly pickFolder?: (title?: string) => Promise<string | null>;
  readonly defaultFolder: () => string;
  readonly writeClipboard?: (text: string) => Promise<unknown>;
};

const EXTENSION = ".kastemplate";

/** File name for a template called `name`: lower-case words joined by dashes. */
export function templateFileName(name: string): string {
  const slug = name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return `${slug === "" ? "template" : slug}${EXTENSION}`;
}

function withExtension(name: string): string {
  const trimmed = name.trim();
  return trimmed.endsWith(EXTENSION) ? trimmed : `${trimmed}${EXTENSION}`;
}

/** The Export sheet: name and describe the template, choose where to save it. */
export function createTemplateExportController(options: TemplateExportOptions) {
  const open = signal(false);
  const name = signal("");
  const description = signal("");
  const folder = signal("");
  const fileName = signal("");
  const busy = signal(false);
  const error = signal<string | null>(null);
  const savedPath = signal<string | null>(null);
  const copied = signal(false);

  const projectName = () => options.currentProject()?.name ?? "";

  function show(): void {
    const project = options.currentProject();
    open.set(true);
    name.set(project?.name ?? "");
    description.set("");
    folder.set(options.defaultFolder());
    fileName.set(templateFileName(project?.name ?? ""));
    error.set(project == null ? "Open a project first: the template is made from its setup." : null);
    savedPath.set(null);
    copied.set(false);
  }

  function rename(next: string): void {
    name.set(next);
    fileName.set(templateFileName(next));
  }

  async function chooseFolder(): Promise<void> {
    const picked = await options.pickFolder?.("Save the template in");
    if (picked != null && picked !== "") {
      folder.set(picked);
    }
  }

  const canSave = () =>
    options.currentProject() != null &&
    name().trim() !== "" &&
    fileName().trim() !== "" &&
    folder().trim() !== "" &&
    !busy();

  async function save(): Promise<void> {
    const client = options.getClient();
    const project = options.currentProject();
    if (client == null || project == null || !canSave()) {
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      savedPath.set(
        await exportProjectTemplate(client, {
          project: project.id,
          name: name().trim(),
          description: description().trim(),
          path: joinPath(folder(), withExtension(fileName())),
        }),
      );
    } catch (caught) {
      error.set(errorMessage(caught));
    } finally {
      busy.set(false);
    }
  }

  async function copyPath(): Promise<void> {
    const path = savedPath();
    if (path == null) {
      return;
    }
    await (options.writeClipboard ?? ((text: string) => Clipboard.writeText(text)))(path);
    copied.set(true);
  }

  return {
    open, name, description, folder, fileName, busy, error, savedPath, copied, projectName,
    show, rename, chooseFolder, canSave, save, copyPath, close: () => open.set(false),
  };
}
