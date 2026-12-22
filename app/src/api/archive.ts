import type {
  ArchiveOptions,
  ArchivePreview,
  ExportReport,
  ImportChoice,
  ImportReport,
  ProjectId,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type {
  ArchiveOptions,
  ArchivePreview,
  ExportReport,
  ImportChoice,
  ImportReport,
};

/**
 * Writes projects into a `.agentspace` file on the daemon machine (`export_projects`).
 * Progress arrives as `export_progress` events while this request is open.
 */
export async function exportProjects(
  client: DaemonClient,
  input: {
    readonly projects: readonly ProjectId[];
    readonly options: ArchiveOptions;
    readonly path: string;
  },
): Promise<ExportReport> {
  const outcome = await client.request({
    type: "export_projects",
    projects: [...input.projects],
    options: input.options,
    path: input.path,
  });
  return expectOutput(outcome, "export_report", "export_projects").report;
}

/** Stops the running export and removes its partial file (`cancel_export`). */
export async function cancelExport(client: DaemonClient): Promise<void> {
  const outcome = await client.request({ type: "cancel_export" });
  expectOutput(outcome, "done", "cancel_export");
}

/** Reads an archive and returns what importing it would do; writes nothing (`inspect_archive`). */
export async function inspectArchive(
  client: DaemonClient,
  path: string,
): Promise<ArchivePreview> {
  const outcome = await client.request({ type: "inspect_archive", path });
  return expectOutput(outcome, "archive_preview", "inspect_archive").preview;
}

/**
 * Imports an archive as chosen per project (`import_archive`).
 * Progress arrives as `import_progress` events while this request is open.
 */
export async function importArchive(
  client: DaemonClient,
  path: string,
  choices: readonly ImportChoice[],
): Promise<ImportReport> {
  const outcome = await client.request({
    type: "import_archive",
    path,
    choices: [...choices],
  });
  return expectOutput(outcome, "import_report", "import_archive").report;
}
