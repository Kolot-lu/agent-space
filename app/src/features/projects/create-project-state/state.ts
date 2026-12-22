import { signal } from "nsh";
import { FolderPicker } from "folder-picker";
import {
  errorMessage,
  inspectFolder,
  isRemoteClient,
  type DaemonClient,
} from "../../../api";
import type { FolderScan, Project } from "../../../generated";
import type {
  OnProjectCreated,
  PickFolderFn,
} from "../project-types";
import { DESCRIPTION_MAX } from "../new-project/constants";
import {
  apisFromClient,
  runCreateSequence,
  type CreateProjectApis,
} from "../new-project/create-sequence";
import { defaultBranchOf } from "../new-project/scan-kind";
import { createRemoteBrowser } from "../new-project/remote-browser";
import { createFolderFlow } from "./folder-flow";
import type { SheetPhase } from "./types";

/**
 * Signals and actions for the New project sheet.
 */
export function createProjectSheetState(options: {
  client?: DaemonClient | null;
  /** Live client of the device the project is created on; wins over `client`. */
  getClient?: () => DaemonClient | null;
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

  const clientNow = (): DaemonClient | null =>
    options.getClient?.() ?? options.client ?? null;

  function resolvePickFolder(): PickFolderFn {
    return options.pickFolder ?? ((title) => FolderPicker.pickFolder(title ?? null));
  }

  function resolveInspect(): (path: string) => Promise<FolderScan> {
    if (options.inspectFolder != null) {
      return options.inspectFolder;
    }
    return (path) => {
      const client = clientNow();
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
    const client = clientNow();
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
    deviceChanged();
  }

  /** The folder picker only exists for this device; a remote one browses or clones instead. */
  const isRemote = (): boolean => isRemoteClient(clientNow());

  function deviceChanged(): void {
    resetDrafts();
    if (isRemote()) {
      void browser.open();
    }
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

  const folder = createFolderFlow({
    phase,
    draftName,
    autoName,
    createFirstCommitChosen,
    createError,
    createBusy,
    pickBusy,
    resolvePickFolder,
    resolveInspect,
    existingProjects: () => options.existingProjects?.() ?? [],
  });

  const browser = createRemoteBrowser({
    client: clientNow,
    onChosen: (path) => folder.applyFolder(path),
  });

  function openExisting(): void {
    const current = phase();
    if (current.kind !== "duplicate") {
      return;
    }
    options.onOpenExisting?.(current.project);
    sheetOpen.set(false);
    resetDrafts();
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
    deviceChanged,
    isRemote,
    browser,
    closeSheet,
    setName,
    setDescription,
    setCoordinatorSetup,
    chooseCreateFirstCommit,
    undoCreateFirstCommit,
    browseFolder: folder.browseFolder,
    changeFolder: folder.changeFolder,
    applyFolder: folder.applyFolder,
    seedReady: folder.seedReady,
    submitCreate,
    canSubmit,
    isDuplicate,
    openExisting,
    primaryLabel,
    firstCommitBranch,
  };
}

export type ProjectSheetState = ReturnType<typeof createProjectSheetState>;
