import { signal } from "nsh";
import { FolderPicker } from "folder-picker";
import { errorMessage } from "../../api";
import { folderBaseName } from "./project-paths";
import type { CreateProjectInput, PickFolderFn } from "./project-types";

const FOLDER_PICK_TITLE = "Open project";

/**
 * Signals and actions for the New project sheet.
 */
export function createProjectSheetState(options: {
  onCreate?: (input: CreateProjectInput) => void | Promise<void>;
  pickFolder?: PickFolderFn;
}) {
  const sheetOpen = signal(false);
  const draftName = signal("");
  const draftPath = signal("");
  const createBusy = signal(false);
  const createError = signal<string | null>(null);
  const pickBusy = signal(false);

  function resolvePickFolder(): PickFolderFn {
    return options.pickFolder ?? ((title) => FolderPicker.pickFolder(title ?? null));
  }

  function openSheet(): void {
    createError.set(null);
    sheetOpen.set(true);
  }

  function closeSheet(): void {
    if (createBusy()) {
      return;
    }
    sheetOpen.set(false);
    createError.set(null);
  }

  async function browseFolder(): Promise<void> {
    pickBusy.set(true);
    createError.set(null);
    try {
      const chosen = await resolvePickFolder()(FOLDER_PICK_TITLE);
      if (chosen == null) {
        return;
      }
      draftPath.set(chosen);
      if (draftName().trim() === "") {
        const base = folderBaseName(chosen);
        if (base !== "") {
          draftName.set(base);
        }
      }
    } catch (err) {
      createError.set(errorMessage(err));
    } finally {
      pickBusy.set(false);
    }
  }

  async function submitCreate(): Promise<void> {
    const name = draftName().trim();
    const path = draftPath().trim();
    if (name === "" || path === "") {
      createError.set("Name and folder are required.");
      return;
    }
    if (options.onCreate == null) {
      createError.set("Create is unavailable.");
      return;
    }
    createBusy.set(true);
    createError.set(null);
    try {
      await options.onCreate({ name, path });
      draftName.set("");
      draftPath.set("");
      sheetOpen.set(false);
    } catch (err) {
      createError.set(errorMessage(err));
    } finally {
      createBusy.set(false);
    }
  }

  return {
    sheetOpen,
    draftName,
    draftPath,
    createBusy,
    createError,
    pickBusy,
    openSheet,
    closeSheet,
    browseFolder,
    submitCreate,
  };
}

export type ProjectSheetState = ReturnType<typeof createProjectSheetState>;
