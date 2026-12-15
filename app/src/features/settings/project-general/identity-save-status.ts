import { cleanup, signal } from "nsh";
import { errorMessage } from "../../../api";
import type { EditorSignal } from "./identity-editor-signals";

/** How long `Saved` stays visible before fading to idle. */
export const SAVED_FADE_MS = 2_000;

/** Debounce for text / emoji drafts while typing. */
export const IDENTITY_SAVE_DEBOUNCE_MS = 700;

export type SaveStatusKind = "idle" | "saving" | "saved" | "error";

export type SaveStatus = {
  readonly kind: SaveStatusKind;
  readonly message?: string;
};

export type IdentitySaveStatus = {
  readonly status: () => SaveStatus;
  readonly runSave: <T>(work: () => Promise<T>) => Promise<T>;
  readonly clearError: () => void;
  readonly dispose: () => void;
};

/**
 * One page-level save signal: Saving… → Saved (then idle), or error text.
 */
export function createIdentitySaveStatus(
  fadeMs: number = SAVED_FADE_MS,
): IdentitySaveStatus {
  const status = signal<SaveStatus>({ kind: "idle" });
  let fadeTimer: ReturnType<typeof setTimeout> | null = null;
  let generation = 0;

  function clearFade(): void {
    if (fadeTimer == null) {
      return;
    }
    clearTimeout(fadeTimer);
    fadeTimer = null;
  }

  function markSaved(myGeneration: number): void {
    if (myGeneration !== generation) {
      return;
    }
    status.set({ kind: "saved" });
    clearFade();
    fadeTimer = setTimeout(() => {
      fadeTimer = null;
      if (myGeneration === generation && status().kind === "saved") {
        status.set({ kind: "idle" });
      }
    }, fadeMs);
  }

  async function runSave<T>(work: () => Promise<T>): Promise<T> {
    const myGeneration = ++generation;
    clearFade();
    status.set({ kind: "saving" });
    try {
      const result = await work();
      markSaved(myGeneration);
      return result;
    } catch (caught) {
      if (myGeneration === generation) {
        const message =
          caught instanceof Error ? caught.message : String(caught);
        status.set({ kind: "error", message });
      }
      throw caught;
    }
  }

  function clearError(): void {
    if (status().kind === "error") {
      status.set({ kind: "idle" });
    }
  }

  function dispose(): void {
    clearFade();
  }

  cleanup(dispose);

  return { status, runSave, clearError, dispose };
}

export type DebouncedSave = {
  readonly schedule: () => void;
  readonly flush: () => void;
  readonly cancel: () => void;
};

/**
 * Schedules `save` after `ms` of quiet; `flush` runs immediately (blur/Enter).
 */
export function createDebouncedSave(
  save: () => void | Promise<void>,
  ms: number = IDENTITY_SAVE_DEBOUNCE_MS,
): DebouncedSave {
  let timer: ReturnType<typeof setTimeout> | null = null;

  function cancel(): void {
    if (timer == null) {
      return;
    }
    clearTimeout(timer);
    timer = null;
  }

  function schedule(): void {
    cancel();
    timer = setTimeout(() => {
      timer = null;
      void save();
    }, ms);
  }

  function flush(): void {
    cancel();
    void save();
  }

  cleanup(cancel);

  return { schedule, flush, cancel };
}

/**
 * Clears field + page errors, runs `work` through save status, maps failures.
 */
export async function runIdentitySave(
  saveStatus: IdentitySaveStatus,
  fieldError: EditorSignal<string | null>,
  work: () => Promise<void>,
): Promise<boolean> {
  fieldError.set(null);
  saveStatus.clearError();
  try {
    await saveStatus.runSave(work);
    return true;
  } catch (caught) {
    fieldError.set(errorMessage(caught));
    return false;
  }
}
