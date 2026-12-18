import { errorMessage } from "../../../api";
import type { FolderScan, Project } from "../../../generated";
import { FOLDER_PICK_TITLE } from "../new-project/constants";
import { findProjectByRoot } from "../new-project/duplicate-folder";
import {
  autoNameFromPath,
  shouldPrefillName,
} from "../new-project/name-prefill";
import { scanKindOf } from "../new-project/scan-kind";
import type { SheetPhase } from "./types";

type StringSignal = { (): string; set(value: string): void };
type NullableStringSignal = {
  (): string | null;
  set(value: string | null): void;
};
type BoolSignal = { (): boolean; set(value: boolean): void };
type PhaseSignal = {
  (): SheetPhase;
  set(value: SheetPhase): void;
};

export type FolderFlowDeps = {
  readonly phase: PhaseSignal;
  readonly draftName: StringSignal;
  readonly autoName: NullableStringSignal;
  readonly createFirstCommitChosen: BoolSignal;
  readonly createError: NullableStringSignal;
  readonly createBusy: BoolSignal;
  readonly pickBusy: BoolSignal;
  readonly resolvePickFolder: () => (title?: string) => Promise<string | null>;
  readonly resolveInspect: () => (path: string) => Promise<FolderScan>;
  readonly existingProjects: () => readonly Project[];
};

/**
 * Folder pick / inspect / ready-or-duplicate transitions for the sheet.
 */
export function createFolderFlow(deps: FolderFlowDeps) {
  function prefillFromPath(path: string): void {
    const nextAuto = autoNameFromPath(path);
    if (shouldPrefillName(deps.draftName(), deps.autoName()) && nextAuto !== "") {
      deps.draftName.set(nextAuto);
      deps.autoName.set(nextAuto);
    }
  }

  function resolveExisting(path: string): Project | null {
    return findProjectByRoot(deps.existingProjects(), path);
  }

  function showReady(path: string, scan: FolderScan): void {
    deps.createFirstCommitChosen.set(false);
    deps.createError.set(null);
    const resolvedPath = scan.root !== "" ? scan.root : path;
    const existing = resolveExisting(resolvedPath);
    if (existing != null) {
      deps.phase.set({
        kind: "duplicate",
        path: resolvedPath,
        project: existing,
      });
      return;
    }
    deps.phase.set({
      kind: "ready",
      path: resolvedPath,
      scan,
      scanKind: scanKindOf(scan),
    });
  }

  function seedReady(path: string, scan: FolderScan): void {
    prefillFromPath(path);
    showReady(path, scan);
  }

  async function applyFolder(path: string): Promise<void> {
    prefillFromPath(path);
    deps.createFirstCommitChosen.set(false);
    deps.createError.set(null);
    deps.phase.set({ kind: "loading", path });
    try {
      const scan = await deps.resolveInspect()(path);
      showReady(path, scan);
    } catch (err) {
      deps.phase.set({ kind: "error", path, message: errorMessage(err) });
    }
  }

  async function browseFolder(): Promise<void> {
    deps.pickBusy.set(true);
    deps.createError.set(null);
    try {
      const chosen = await deps.resolvePickFolder()(FOLDER_PICK_TITLE);
      if (chosen == null) {
        return;
      }
      // Inspect before leaving the choose phase so the Browse press
      // continuation is not dropped when ChooseFolder unmounts.
      prefillFromPath(chosen);
      deps.createFirstCommitChosen.set(false);
      const scan = await deps.resolveInspect()(chosen);
      showReady(chosen, scan);
    } catch (err) {
      deps.createError.set(errorMessage(err));
    } finally {
      deps.pickBusy.set(false);
    }
  }

  function changeFolder(): void {
    if (deps.createBusy()) {
      return;
    }
    deps.phase.set({ kind: "choose" });
    deps.createFirstCommitChosen.set(false);
    deps.createError.set(null);
  }

  return {
    seedReady,
    applyFolder,
    browseFolder,
    changeFolder,
  };
}
