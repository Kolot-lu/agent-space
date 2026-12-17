import { signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import { getPanicPreview, panic } from "../../api/panic";
import type { Project } from "../../generated";
import { panicPreviewView, panicResultView } from "./map";
import type { PanicPreviewView, PanicResultView } from "./preview";

export type PanicControllerDeps = {
  readonly getClient: () => DaemonClient | null;
  readonly getProjects: () => readonly Project[];
};

/**
 * Owns Panic dialog open/load/confirm state for the shell.
 */
export function createPanicController(deps: PanicControllerDeps) {
  const open = signal(false);
  const preview = signal<PanicPreviewView | null>(null);
  const result = signal<PanicResultView | null>(null);
  const busy = signal(false);
  const error = signal<string | null>(null);

  function close(): void {
    if (busy()) {
      return;
    }
    open.set(false);
    error.set(null);
  }

  async function openDialog(): Promise<void> {
    error.set(null);
    busy.set(false);
    preview.set(null);
    open.set(true);
    const client = deps.getClient();
    if (client == null || client.status !== "open") {
      error.set("daemon unreachable");
      preview.set(emptyPreview());
      return;
    }
    try {
      const wire = await getPanicPreview(client);
      preview.set(panicPreviewView(wire, deps.getProjects()));
    } catch (err) {
      error.set(errorMessage(err));
      preview.set(emptyPreview());
    }
  }

  async function confirm(): Promise<void> {
    const client = deps.getClient();
    if (client == null || client.status !== "open") {
      error.set("daemon unreachable");
      return;
    }
    busy.set(true);
    error.set(null);
    try {
      const report = await panic(client);
      result.set(panicResultView(report));
      open.set(false);
    } catch (err) {
      error.set(errorMessage(err));
    } finally {
      busy.set(false);
    }
  }

  function dismissResult(): void {
    result.set(null);
  }

  /** Test / screenshot seed for an already-known preview. */
  function seedPreview(next: PanicPreviewView): void {
    preview.set(next);
    error.set(null);
    busy.set(false);
    open.set(true);
  }

  /** Test / screenshot seed for the result banner. */
  function seedResult(next: PanicResultView): void {
    result.set(next);
  }

  return {
    open,
    preview,
    result,
    busy,
    error,
    openDialog,
    confirm,
    close,
    dismissResult,
    seedPreview,
    seedResult,
  };
}

export type PanicController = ReturnType<typeof createPanicController>;

function emptyPreview(): PanicPreviewView {
  return {
    runningCommands: 0,
    queuedCommands: 0,
    agentCount: 0,
    projectNames: [],
  };
}
