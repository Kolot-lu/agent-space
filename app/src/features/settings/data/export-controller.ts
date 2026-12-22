import { Clipboard, signal } from "nsh";
import {
  cancelExport,
  errorMessage,
  exportProjects,
  listProjects,
  type DaemonClient,
} from "../../../api";
import type { ExportReport, Project, ProjectId } from "../../../generated";
import {
  defaultArchiveName,
  exportPercent,
  joinPath,
  withArchiveExtension,
} from "./archive-format";

export type ExportPhase = "closed" | "choose" | "progress" | "done";

export type ExportProgressView = {
  readonly name: string;
  readonly index: number;
  readonly total: number;
  readonly entity: string;
  readonly rows: number;
  readonly bytes: number;
  readonly percent: number;
};

export type ExportController = ReturnType<typeof createExportController>;

export type ExportControllerOptions = {
  readonly getClient: () => DaemonClient | null;
  /** Native folder dialog; `null` when cancelled. */
  readonly pickFolder?: (title?: string) => Promise<string | null>;
  /** Folder the file lands in until the user picks another. */
  readonly defaultFolder: () => string;
  readonly now?: () => Date;
  /** Clipboard writer; defaults to the system clipboard. */
  readonly writeClipboard?: (text: string) => Promise<unknown>;
};

/**
 * Owns the Export sheet: project choice, options, destination, live progress, cancel, result.
 */
export function createExportController(options: ExportControllerOptions) {
  const phase = signal<ExportPhase>("closed");
  const projects = signal<readonly Project[]>([]);
  const selected = signal<ReadonlySet<string>>(new Set());
  const includeHistory = signal(false);
  const includeIndex = signal(false);
  const folder = signal("");
  const fileName = signal("");
  const error = signal<string | null>(null);
  const progress = signal<ExportProgressView | null>(null);
  const cancelling = signal(false);
  const report = signal<ExportReport | null>(null);
  const copied = signal(false);
  let entities = new Set<string>();
  let unsubscribe: (() => void) | null = null;

  function now(): Date {
    return options.now?.() ?? new Date();
  }

  function stopListening(): void {
    unsubscribe?.();
    unsubscribe = null;
  }

  function listen(client: DaemonClient): void {
    stopListening();
    unsubscribe = client.subscribe((event) => {
      if (event.type !== "export_progress") {
        return;
      }
      if (progress()?.index !== event.index) {
        entities = new Set();
      }
      entities.add(event.entity);
      progress.set({
        name: event.name,
        index: event.index,
        total: event.total,
        entity: event.entity,
        rows: event.rows,
        bytes: event.bytes,
        percent: exportPercent(event.index, event.total, entities.size),
      });
    });
  }

  async function open(): Promise<void> {
    phase.set("choose");
    error.set(null);
    report.set(null);
    copied.set(false);
    progress.set(null);
    cancelling.set(false);
    includeHistory.set(false);
    includeIndex.set(false);
    folder.set(options.defaultFolder());
    fileName.set(defaultArchiveName(now()));
    const client = options.getClient();
    if (client == null) {
      error.set("Daemon unreachable");
      return;
    }
    try {
      const all = await listProjects(client);
      projects.set(all);
      selected.set(new Set(all.map((project) => project.id)));
    } catch (caught) {
      error.set(errorMessage(caught));
    }
  }

  function close(): void {
    if (phase() === "progress") {
      return;
    }
    stopListening();
    phase.set("closed");
  }

  function toggleProject(id: ProjectId): void {
    const next = new Set(selected());
    if (!next.delete(id)) {
      next.add(id);
    }
    selected.set(next);
  }

  function toggleAll(): void {
    const everyone = projects().length > 0 && selected().size === projects().length;
    selected.set(everyone ? new Set() : new Set(projects().map((project) => project.id)));
  }

  async function chooseFolder(): Promise<void> {
    const picked = await options.pickFolder?.("Save the export in");
    if (picked != null && picked !== "") {
      folder.set(picked);
    }
  }

  function targetPath(): string {
    return joinPath(folder(), withArchiveExtension(fileName()));
  }

  function canExport(): boolean {
    return (
      selected().size > 0 && folder().trim() !== "" && fileName().trim() !== ""
    );
  }

  async function start(): Promise<void> {
    const client = options.getClient();
    if (client == null || !canExport() || phase() === "progress") {
      return;
    }
    error.set(null);
    cancelling.set(false);
    progress.set(null);
    entities = new Set();
    phase.set("progress");
    listen(client);
    try {
      const done = await exportProjects(client, {
        projects: projects()
          .filter((project) => selected().has(project.id))
          .map((project) => project.id),
        options: {
          include_history: includeHistory(),
          include_index: includeIndex(),
          include_attachments: includeHistory(),
        },
        path: targetPath(),
      });
      report.set(done);
      phase.set("done");
    } catch (caught) {
      error.set(cancelling() ? null : errorMessage(caught));
      phase.set("choose");
    } finally {
      stopListening();
      cancelling.set(false);
    }
  }

  async function cancel(): Promise<void> {
    const client = options.getClient();
    if (client == null || phase() !== "progress" || cancelling()) {
      return;
    }
    cancelling.set(true);
    try {
      await cancelExport(client);
    } catch (caught) {
      cancelling.set(false);
      error.set(errorMessage(caught));
    }
  }

  async function copyPath(): Promise<void> {
    const path = report()?.path;
    if (path == null) {
      return;
    }
    const write = options.writeClipboard ?? ((text: string) => Clipboard.writeText(text));
    await write(path);
    copied.set(true);
  }

  /** Test and screenshot seed for a given phase. */
  function seed(input: {
    readonly phase: ExportPhase;
    readonly projects?: readonly Project[];
    readonly progress?: ExportProgressView | null;
    readonly report?: ExportReport | null;
    readonly error?: string | null;
  }): void {
    if (input.projects != null) {
      projects.set(input.projects);
      selected.set(new Set(input.projects.map((project) => project.id)));
    }
    folder.set(options.defaultFolder());
    fileName.set(defaultArchiveName(now()));
    progress.set(input.progress ?? null);
    report.set(input.report ?? null);
    error.set(input.error ?? null);
    phase.set(input.phase);
  }

  return {
    phase,
    projects,
    selected,
    includeHistory,
    includeIndex,
    folder,
    fileName,
    error,
    progress,
    cancelling,
    report,
    copied,
    copyPath,
    open,
    close,
    toggleProject,
    toggleAll,
    chooseFolder,
    targetPath,
    canExport,
    start,
    cancel,
    seed,
    dispose: stopListening,
  };
}
