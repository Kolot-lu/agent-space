import { signal } from "nsh";
import { FolderPicker } from "folder-picker";
import {
  errorMessage,
  inspectFolder,
  type DaemonClient,
} from "../../api";
import type { FolderScan, Project } from "../../generated";
import type {
  OnProjectCreated,
  PickFolderFn,
} from "./project-types";
import { DESCRIPTION_MAX, FOLDER_PICK_TITLE } from "./new-project/constants";
import {
  apisFromClient,
  runCreateSequence,
  type CreateProjectApis,
} from "./new-project/create-sequence";
import { findProjectByRoot } from "./new-project/duplicate-folder";
import {
  autoNameFromPath,
  shouldPrefillName,
} from "./new-project/name-prefill";
import {
  defaultBranchOf,
  scanKindOf,
  type ScanKind,
} from "./new-project/scan-kind";

export type SheetPhase =
  | { readonly kind: "choose" }
  | { readonly kind: "loading"; readonly path: string }
  | { readonly kind: "error"; readonly path: string; readonly message: string }
  | {
      readonly kind: "ready";
      readonly path: string;
      readonly scan: FolderScan;
      readonly scanKind: ScanKind;
    }
  | {
      readonly kind: "duplicate";
      readonly path: string;
      readonly project: Project;
    };

/**
 * Signals and actions for the New project sheet.
 */
export function createProjectSheetState(options: {
  client?: DaemonClient | null;
  onCreated?: OnProjectCreated;
  pickFolder?: PickFolderFn;
  /** Test injection; defaults to API wrappers around `client`. */
  apis?: CreateProjectApis;
  inspectFolder?: (path: string) => Promise<FolderScan>;
  /** Existing projects for duplicate-folder detection (live getter). */
  existingProjects?: () => readonly Project[];
  /** Opens an already-registered project from the duplicate state. */
  onOpenExisting?: (project: Project) => void;
}) {
  const sheetOpen = signal(false);
  const phase = signal<SheetPhase>({ kind: "choose" });
  const draftName = signal("");
  const draftDescription = signal("");
  const autoName = signal<string | null>(null);
  const coordinatorSetup = signal(true);
  const createFirstCommitChosen = signal(false);
  const createBusy = signal(false);
  const createError = signal<string | null>(null);
  const pickBusy = signal(false);

  function resolvePickFolder(): PickFolderFn {
    return options.pickFolder ?? ((title) => FolderPicker.pickFolder(title ?? null));
  }

  function resolveInspect(): (path: string) => Promise<FolderScan> {
    if (options.inspectFolder != null) {
      return options.inspectFolder;
    }
    return (path) => {
      const client = options.client;
      if (client == null) {
        return Promise.reject(new Error("Daemon unavailable."));
      }
      return inspectFolder(client, path);
    };
  }

  function resolveApis(): CreateProjectApis | null {
    if (options.apis != null) {
      return options.apis;
    }
    const client = options.client;
    if (client == null) {
      return null;
    }
    return apisFromClient(client);
  }

  function resetDrafts(): void {
    draftName.set("");
    draftDescription.set("");
    autoName.set(null);
    coordinatorSetup.set(true);
    createFirstCommitChosen.set(false);
    createError.set(null);
    phase.set({ kind: "choose" });
  }

  function openSheet(): void {
    resetDrafts();
    sheetOpen.set(true);
  }

  function closeSheet(): void {
    if (createBusy()) {
      return;
    }
    sheetOpen.set(false);
    createError.set(null);
  }

  function setName(value: string): void {
    draftName.set(value);
  }

  function setDescription(value: string): void {
    draftDescription.set(value.slice(0, DESCRIPTION_MAX));
  }

  function setCoordinatorSetup(value: boolean): void {
    coordinatorSetup.set(value);
  }

  function chooseCreateFirstCommit(): void {
    createFirstCommitChosen.set(true);
  }

  function undoCreateFirstCommit(): void {
    createFirstCommitChosen.set(false);
  }

  function prefillFromPath(path: string): void {
    const nextAuto = autoNameFromPath(path);
    if (shouldPrefillName(draftName(), autoName()) && nextAuto !== "") {
      draftName.set(nextAuto);
      autoName.set(nextAuto);
    }
  }

  function resolveExisting(path: string): Project | null {
    const list = options.existingProjects?.() ?? [];
    return findProjectByRoot(list, path);
  }

  function showReady(path: string, scan: FolderScan): void {
    createFirstCommitChosen.set(false);
    createError.set(null);
    const resolvedPath = scan.root !== "" ? scan.root : path;
    const existing = resolveExisting(resolvedPath);
    if (existing != null) {
      phase.set({
        kind: "duplicate",
        path: resolvedPath,
        project: existing,
      });
      return;
    }
    phase.set({
      kind: "ready",
      path: resolvedPath,
      scan,
      scanKind: scanKindOf(scan),
    });
  }

  function openExisting(): void {
    const current = phase();
    if (current.kind !== "duplicate") {
      return;
    }
    options.onOpenExisting?.(current.project);
    sheetOpen.set(false);
    resetDrafts();
  }

  /**
   * Seeds a successful scan without calling the daemon (tests / screenshots).
   */
  function seedReady(path: string, scan: FolderScan): void {
    prefillFromPath(path);
    showReady(path, scan);
  }

  async function applyFolder(path: string): Promise<void> {
    prefillFromPath(path);
    createFirstCommitChosen.set(false);
    createError.set(null);
    phase.set({ kind: "loading", path });
    try {
      const scan = await resolveInspect()(path);
      showReady(path, scan);
    } catch (err) {
      phase.set({ kind: "error", path, message: errorMessage(err) });
    }
  }

  async function browseFolder(): Promise<void> {
    pickBusy.set(true);
    createError.set(null);
    try {
      const chosen = await resolvePickFolder()(FOLDER_PICK_TITLE);
      if (chosen == null) {
        return;
      }
      // Inspect before leaving the choose phase so the Browse press
      // continuation is not dropped when ChooseFolder unmounts.
      prefillFromPath(chosen);
      createFirstCommitChosen.set(false);
      const scan = await resolveInspect()(chosen);
      showReady(chosen, scan);
    } catch (err) {
      createError.set(errorMessage(err));
    } finally {
      pickBusy.set(false);
    }
  }

  function changeFolder(): void {
    if (createBusy()) {
      return;
    }
    phase.set({ kind: "choose" });
    createFirstCommitChosen.set(false);
    createError.set(null);
  }

  function primaryLabel(): string {
    if (phase().kind !== "ready" || !coordinatorSetup()) {
      return "Create project";
    }
    return "Create and open Feed";
  }

  function canSubmit(): boolean {
    const current = phase();
    if (current.kind !== "ready") {
      return false;
    }
    if (draftName().trim() === "") {
      return false;
    }
    if (createBusy() || pickBusy()) {
      return false;
    }
    return true;
  }

  function isDuplicate(): boolean {
    return phase().kind === "duplicate";
  }

  async function submitCreate(): Promise<void> {
    const current = phase();
    if (current.kind !== "ready") {
      createError.set("Choose a folder first.");
      return;
    }
    const name = draftName().trim();
    if (name === "") {
      createError.set("Name is required.");
      return;
    }
    const apis = resolveApis();
    if (apis == null || options.onCreated == null) {
      createError.set("Create is unavailable.");
      return;
    }
    createBusy.set(true);
    createError.set(null);
    try {
      const result = await runCreateSequence(apis, {
        name,
        path: current.path,
        description: draftDescription(),
        scan: current.scan,
        createFirstCommitChosen: createFirstCommitChosen(),
        openFeed: coordinatorSetup(),
      });
      sheetOpen.set(false);
      resetDrafts();
      await options.onCreated(result.project, {
        openFeed: result.openFeed,
        followUpError: result.followUpError,
      });
    } catch (err) {
      createError.set(errorMessage(err));
    } finally {
      createBusy.set(false);
    }
  }

  function firstCommitBranch(): string {
    const current = phase();
    if (current.kind !== "ready") {
      return "main";
    }
    return defaultBranchOf(current.scan);
  }

  return {
    sheetOpen,
    phase,
    draftName,
    draftDescription,
    coordinatorSetup,
    createFirstCommitChosen,
    createBusy,
    createError,
    pickBusy,
    openSheet,
    closeSheet,
    setName,
    setDescription,
    setCoordinatorSetup,
    chooseCreateFirstCommit,
    undoCreateFirstCommit,
    browseFolder,
    changeFolder,
    applyFolder,
    seedReady,
    submitCreate,
    canSubmit,
    isDuplicate,
    openExisting,
    primaryLabel,
    firstCommitBranch,
  };
}

export type ProjectSheetState = ReturnType<typeof createProjectSheetState>;
