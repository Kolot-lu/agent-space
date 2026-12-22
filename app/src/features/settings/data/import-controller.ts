import { signal } from "nsh";
import {
  errorMessage,
  importArchive,
  inspectArchive,
  type DaemonClient,
} from "../../../api";
import type {
  ArchivePreview,
  ImportChoice,
  ImportMode,
  ImportReport,
  RepoSelection,
} from "../../../generated";
import { baseName, joinPath } from "./archive-format";

export type ImportPhase = "closed" | "pick" | "review" | "progress" | "result";

/** What the user chose for one archived repo; absent means "find it or leave it missing". */
export type RepoDraft =
  | { readonly kind: "folder"; readonly path: string; readonly confirmMismatch: boolean }
  | { readonly kind: "clone"; readonly url: string; readonly into: string };

export type ImportProgressView = { readonly done: number; readonly total: number };

export type ImportController = ReturnType<typeof createImportController>;

export type ImportControllerOptions = {
  readonly getClient: () => DaemonClient | null;
  readonly pickFolder?: (title?: string) => Promise<string | null>;
  /** Native file dialog (first path wins); empty when cancelled. */
  readonly pickFiles?: (title?: string) => Promise<readonly string[]>;
};

const repoKey = (project: string, repo: string): string => `${project}\u0000${repo}`;

/**
 * Owns the Import sheet: file, dry-run preview, per-project mode / repo choices, progress, report.
 */
export function createImportController(options: ImportControllerOptions) {
  const phase = signal<ImportPhase>("closed");
  const path = signal("");
  const preview = signal<ArchivePreview | null>(null);
  const modes = signal<Readonly<Record<string, ImportMode>>>({});
  const repos = signal<Readonly<Record<string, RepoDraft>>>({});
  const error = signal<string | null>(null);
  const inspecting = signal(false);
  const progress = signal<ImportProgressView | null>(null);
  const report = signal<ImportReport | null>(null);
  let unsubscribe: (() => void) | null = null;

  function stopListening(): void {
    unsubscribe?.();
    unsubscribe = null;
  }

  function open(): void {
    stopListening();
    phase.set("pick");
    path.set("");
    preview.set(null);
    modes.set({});
    repos.set({});
    error.set(null);
    progress.set(null);
    report.set(null);
  }

  function close(): void {
    if (phase() === "progress") {
      return;
    }
    stopListening();
    phase.set("closed");
  }

  function setPath(next: string): void {
    path.set(next);
  }

  async function chooseFile(): Promise<void> {
    const picked = await options.pickFiles?.("Choose a .agentspace file");
    const first = picked?.[0];
    if (first != null && first !== "") {
      path.set(first);
      await inspect();
    }
  }

  async function inspect(): Promise<void> {
    const client = options.getClient();
    const target = path().trim();
    if (client == null || target === "" || inspecting()) {
      return;
    }
    inspecting.set(true);
    error.set(null);
    try {
      const found = await inspectArchive(client, target);
      preview.set(found);
      modes.set(
        Object.fromEntries(
          found.projects.map((project) => [project.id, "copy" as ImportMode]),
        ),
      );
      repos.set({});
      phase.set("review");
    } catch (caught) {
      error.set(errorMessage(caught));
    } finally {
      inspecting.set(false);
    }
  }

  /** Back to the file step, e.g. "Choose another…". */
  function chooseAnother(): void {
    preview.set(null);
    error.set(null);
    phase.set("pick");
  }

  function setMode(project: string, mode: ImportMode): void {
    modes.set({ ...modes(), [project]: mode });
  }

  function repoDraft(project: string, repo: string): RepoDraft | undefined {
    return repos()[repoKey(project, repo)];
  }

  function setRepo(project: string, repo: string, draft: RepoDraft | null): void {
    const next = { ...repos() };
    if (draft == null) {
      delete next[repoKey(project, repo)];
    } else {
      next[repoKey(project, repo)] = draft;
    }
    repos.set(next);
  }

  async function chooseRepoFolder(project: string, repo: string): Promise<void> {
    const picked = await options.pickFolder?.(`Folder of ${repo}`);
    if (picked != null && picked !== "") {
      setRepo(project, repo, { kind: "folder", path: picked, confirmMismatch: false });
    }
  }

  async function chooseCloneTarget(
    project: string,
    repo: string,
    url: string,
  ): Promise<void> {
    const picked = await options.pickFolder?.(`Clone ${repo} into`);
    if (picked != null && picked !== "") {
      setRepo(project, repo, { kind: "clone", url, into: joinPath(picked, repo) });
    }
  }

  function toggleMismatch(project: string, repo: string): void {
    const draft = repoDraft(project, repo);
    if (draft?.kind === "folder") {
      setRepo(project, repo, { ...draft, confirmMismatch: !draft.confirmMismatch });
    }
  }

  function selections(project: string): RepoSelection[] {
    const found = preview()?.projects.find((entry) => entry.id === project);
    const out: RepoSelection[] = [];
    for (const repo of found?.repos ?? []) {
      const draft = repoDraft(project, repo.name);
      if (draft == null) {
        continue;
      }
      out.push({
        repo: repo.name,
        choice:
          draft.kind === "folder"
            ? { type: "use_folder", path: draft.path }
            : { type: "clone", url: draft.url, into: draft.into },
        confirm_mismatch: draft.kind === "folder" && draft.confirmMismatch,
      });
    }
    return out;
  }

  function choices(): ImportChoice[] {
    return (preview()?.projects ?? []).map((project) => ({
      project: project.id,
      mode: modes()[project.id] ?? "copy",
      repos: selections(project.id),
    }));
  }

  function importCount(): number {
    return choices().filter((choice) => choice.mode !== "skip").length;
  }

  async function start(): Promise<void> {
    const client = options.getClient();
    if (client == null || importCount() === 0 || phase() === "progress") {
      return;
    }
    error.set(null);
    progress.set({ done: 0, total: importCount() });
    phase.set("progress");
    stopListening();
    unsubscribe = client.subscribe((event) => {
      if (event.type === "import_progress") {
        progress.set({ done: event.done, total: event.total });
      }
    });
    try {
      report.set(await importArchive(client, path().trim(), choices()));
      phase.set("result");
    } catch (caught) {
      error.set(errorMessage(caught));
      phase.set("review");
    } finally {
      stopListening();
    }
  }

  /** Test and screenshot seed for a given phase. */
  function seed(input: {
    readonly phase: ImportPhase;
    readonly path?: string;
    readonly preview?: ArchivePreview;
    readonly progress?: ImportProgressView | null;
    readonly report?: ImportReport | null;
    readonly error?: string | null;
  }): void {
    path.set(input.path ?? "");
    preview.set(input.preview ?? null);
    modes.set(
      Object.fromEntries(
        (input.preview?.projects ?? []).map((project) => [project.id, "copy" as ImportMode]),
      ),
    );
    phase.set(input.phase);
    progress.set(input.progress ?? null);
    error.set(input.error ?? null);
    report.set(input.report ?? null);
  }

  return {
    phase,
    path,
    preview,
    modes,
    error,
    inspecting,
    progress,
    report,
    open,
    close,
    setPath,
    chooseFile,
    inspect,
    chooseAnother,
    setMode,
    repoDraft,
    setRepo,
    chooseRepoFolder,
    chooseCloneTarget,
    toggleMismatch,
    choices,
    importCount,
    start,
    seed,
    fileLabel: () => baseName(path()),
    dispose: stopListening,
  };
}
