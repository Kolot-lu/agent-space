import { signal } from "nsh";
import {
  errorMessage,
  importTemplate,
  type DaemonClient,
  type TemplateSourceDto,
} from "../../../api";

export type TemplateImportMode = "git" | "file";

export type TemplateImportController = ReturnType<typeof createTemplateImportController>;

export type TemplateImportOptions = {
  readonly getClient: () => DaemonClient | null;
  readonly pickFiles?: (title?: string) => Promise<readonly string[]>;
  /** Called with the new template's id after a successful import. */
  readonly onImported: (id: string) => void;
};

/** The Import sheets: from a git repository (URL + optional folder) or from a file path. */
export function createTemplateImportController(options: TemplateImportOptions) {
  const mode = signal<TemplateImportMode | null>(null);
  const url = signal("");
  const subPath = signal("");
  const filePath = signal("");
  const busy = signal(false);
  const error = signal<string | null>(null);

  function show(next: TemplateImportMode): void {
    mode.set(next);
    url.set("");
    subPath.set("");
    filePath.set("");
    error.set(null);
    busy.set(false);
  }

  async function chooseFile(): Promise<void> {
    const picked = (await options.pickFiles?.("Choose a template file")) ?? [];
    if (picked[0] != null) {
      filePath.set(picked[0]);
    }
  }

  function source(): TemplateSourceDto | null {
    if (mode() === "file") {
      const path = filePath().trim();
      return path === "" ? null : { type: "file", path };
    }
    const repo = url().trim();
    const sub = subPath().trim();
    return repo === "" ? null : { type: "git", url: repo, ...(sub === "" ? {} : { path: sub }) };
  }

  async function submit(): Promise<void> {
    if (busy()) {
      return;
    }
    const next = source();
    if (next == null) {
      error.set(mode() === "file" ? "Enter the path of a template file." : "Enter the repository URL.");
      return;
    }
    const client = options.getClient();
    if (client == null) {
      error.set("Daemon unreachable");
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      const imported = await importTemplate(client, next);
      mode.set(null);
      options.onImported(imported.id);
    } catch (caught) {
      error.set(errorMessage(caught));
    } finally {
      busy.set(false);
    }
  }

  return { mode, url, subPath, filePath, busy, error, show, chooseFile, submit, close: () => mode.set(null) };
}
