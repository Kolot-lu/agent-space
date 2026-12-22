import type { Command } from "../../../generated";
import { SAMPLE_PROJECTS } from "../../projects/sample-projects";
import { createToolingFake, type FakeReply, type ToolingFake } from "../../tooling/tooling-fake";
import {
  sampleArchivePreview,
  sampleExportReport,
  sampleImportReport,
} from "./archive-fixtures";

export type ArchiveFakeOptions = {
  /** Message the daemon returns for `inspect_archive`. */
  readonly inspectFails?: string;
  /** Message the daemon returns for `export_projects`. */
  readonly exportFails?: string;
  /** Message the daemon returns for `import_archive`. */
  readonly importFails?: string;
  /** The import report carries a refused Replace. */
  readonly replaceRefused?: boolean;
};

/** In-memory daemon for the Export and Import sheets (tests and screenshots). */
export function createArchiveFakeClient(options: ArchiveFakeOptions = {}): ToolingFake {
  const answer = (command: Command): FakeReply => {
    switch (command.type) {
      case "list_projects":
        return { type: "projects", projects: [...SAMPLE_PROJECTS.slice(0, 2)] };
      case "inspect_archive":
        return options.inspectFails != null
          ? { fail: options.inspectFails }
          : { type: "archive_preview", preview: sampleArchivePreview() };
      case "export_projects":
        return options.exportFails != null
          ? { fail: options.exportFails }
          : { type: "export_report", report: sampleExportReport() };
      case "import_archive":
        return options.importFails != null
          ? { fail: options.importFails }
          : { type: "import_report", report: sampleImportReport(options.replaceRefused === true) };
      default:
        return { type: "done" };
    }
  };
  return createToolingFake("archive-harness", answer);
}
