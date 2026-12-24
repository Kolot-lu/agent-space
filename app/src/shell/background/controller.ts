import { signal } from "nsh";
import {
  errorMessage,
  getPendingWork,
  isSidecarRunning,
  keepDaemonRunning,
  loadQuitChoice,
  NO_PENDING_WORK,
  saveQuitChoice,
  stopDaemon,
  type DaemonClient,
  type DaemonRunInfo,
  type QuitChoice,
  type StopDaemonResult,
} from "../../api";
import type { PendingWork } from "../../generated";
import { workAgents, workTotal } from "../../features/settings";
import { planQuit, ranWithoutApp, type QuitPlan } from "./model";
import type { QuitApp } from "./quit-hook";

/** Daemon calls the controller makes; real ones by default, fakes in tests. */
export type BackgroundDaemonOps = {
  readonly pendingWork: (client: DaemonClient) => Promise<PendingWork>;
  readonly stop: (client: DaemonClient, force: boolean) => Promise<StopDaemonResult>;
  readonly keepRunning: (client: DaemonClient, keep: boolean) => Promise<void>;
  readonly sidecarUp: () => Promise<boolean>;
  readonly loadChoice: () => Promise<QuitChoice>;
  readonly saveChoice: (choice: QuitChoice) => Promise<void>;
};

const REAL_OPS: BackgroundDaemonOps = {
  pendingWork: getPendingWork,
  stop: stopDaemon,
  keepRunning: keepDaemonRunning,
  sidecarUp: isSidecarRunning,
  loadChoice: () => loadQuitChoice(),
  saveChoice: (choice) => saveQuitChoice(choice),
};

export type BackgroundSessionDeps = {
  /** Client of this machine's daemon (never a remote device's). */
  readonly localClient: () => DaemonClient | null;
  /** Ensures the daemon runs and connects again (the Start button). */
  readonly reconnect: () => Promise<void>;
  readonly app: QuitApp;
  readonly ops?: Partial<BackgroundDaemonOps>;
  readonly appStartMs?: number;
};

/** The service's state as the Settings card and the top bar show it. */
export type ServiceState = "running" | "stopping" | "stopped" | "starting";

/** A daemon the app found running before it started. */
export type AttachedInBackground = { readonly sinceMs: number; readonly agents: number };

/** What the quit dialog and the stop confirmation list. */
export type WorkPrompt = { readonly work: PendingWork };

/** Quit answers from the dialog. */
export type QuitAnswer = "keep" | "stop" | "cancel";

/**
 * Who started the local daemon, the quit flow (stop when idle, ask while work is pending) and the
 * Stop / Start actions of Settings › Background service.
 */
export function createBackgroundSession(deps: BackgroundSessionDeps) {
  const ops: BackgroundDaemonOps = { ...REAL_OPS, ...deps.ops };
  const appStartMs = deps.appStartMs ?? Date.now();
  const run = signal<DaemonRunInfo | null>(null);
  const attached = signal<AttachedInBackground | null>(null);
  const choice = signal<QuitChoice>("ask");
  const quitDialog = signal<WorkPrompt | null>(null);
  const quitting = signal(false);
  const service = signal<ServiceState>("running");
  const stopConfirm = signal<WorkPrompt | null>(null);
  const sidecar = signal<boolean | null>(null);
  const error = signal<string | null>(null);

  /** A quit request is being decided (before a dialog opens or the quit starts). */
  let deciding = false;

  void ops.loadChoice().then((stored) => choice.set(stored));

  function openClient(): DaemonClient | null {
    const client = deps.localClient();
    return client != null && client.status === "open" ? client : null;
  }

  async function working(client: DaemonClient): Promise<PendingWork> {
    try {
      return await ops.pendingWork(client);
    } catch {
      return NO_PENDING_WORK;
    }
  }

  /** A welcome from this machine's daemon. */
  function bindClient(client: DaemonClient, info: DaemonRunInfo): void {
    run.set(info);
    service.set("running");
    stopConfirm.set(null);
    error.set(null);
    void refreshSidecar();
    if (attached() == null && ranWithoutApp(info, appStartMs) && info.startedAtMs != null) {
      const sinceMs = info.startedAtMs;
      void working(client).then((work) => attached.set({ sinceMs, agents: workAgents(work) }));
    }
  }

  async function refreshSidecar(): Promise<void> {
    sidecar.set(await ops.sidecarUp().catch(() => false));
  }

  function finishQuit(): void {
    quitDialog.set(null);
    deps.app.quit();
  }

  /** Runs `step` against the daemon and quits whatever happens to it. */
  async function thenQuit(step: (client: DaemonClient) => Promise<unknown>): Promise<void> {
    const client = openClient();
    quitting.set(true);
    try {
      if (client != null) {
        await step(client);
      }
    } catch {
      // The daemon is gone or refused: quitting must not hang on it.
    } finally {
      quitting.set(false);
      finishQuit();
    }
  }

  async function applyPlan(plan: QuitPlan, work: PendingWork): Promise<void> {
    switch (plan) {
      case "quit":
        return finishQuit();
      case "ask":
        return quitDialog.set({ work });
      case "keep":
        return thenQuit((client) => ops.keepRunning(client, true));
      case "stop_agents":
        return thenQuit((client) => ops.stop(client, true));
      case "stop":
        return stopIdleThenQuit();
    }
  }

  /** Stops an idle daemon; work that started meanwhile turns it into the busy path. */
  async function stopIdleThenQuit(): Promise<void> {
    const client = openClient();
    if (client == null) {
      return finishQuit();
    }
    let answer: StopDaemonResult = "stopped";
    try {
      answer = await ops.stop(client, false);
    } catch {
      return finishQuit();
    }
    if (answer === "stopped") {
      return finishQuit();
    }
    const work = await working(client);
    const busy = Math.max(1, workTotal(work));
    const next = planQuit({ run: run(), connected: true, working: busy, choice: choice() });
    return applyPlan(next, work);
  }

  /** The user asked to quit the app (quit key, menu, or the window's close on Windows/Linux). */
  async function requestQuit(): Promise<void> {
    if (deciding || quitDialog() != null || quitting()) {
      return;
    }
    deciding = true;
    try {
      const client = openClient();
      const work = client == null ? NO_PENDING_WORK : await working(client);
      const total = workTotal(work);
      const plan = planQuit({ run: run(), connected: client != null, working: total, choice: choice() });
      await applyPlan(plan, work);
    } finally {
      deciding = false;
    }
  }

  async function answerQuit(answer: QuitAnswer, remember: boolean): Promise<void> {
    if (answer === "cancel") {
      quitDialog.set(null);
      deps.app.cancelQuitRequest();
      return;
    }
    if (remember) {
      await setChoice(answer);
    }
    await thenQuit((client) =>
      answer === "keep" ? ops.keepRunning(client, true) : ops.stop(client, true),
    );
  }

  async function setChoice(next: QuitChoice): Promise<void> {
    choice.set(next);
    await ops.saveChoice(next).catch((err: unknown) => error.set(errorMessage(err)));
  }

  /** Settings › Stop KAS service: confirms first while work is pending. */
  async function requestStopService(): Promise<void> {
    const client = openClient();
    if (client == null) {
      return;
    }
    const work = await working(client);
    if (workTotal(work) > 0) {
      stopConfirm.set({ work });
      return;
    }
    await stopService(false);
  }

  async function stopService(force: boolean): Promise<void> {
    const client = openClient();
    if (client == null) {
      stopConfirm.set(null);
      return;
    }
    service.set("stopping");
    error.set(null);
    try {
      const answer = await ops.stop(client, force);
      if (answer === "busy") {
        service.set("running");
        stopConfirm.set({ work: await working(client) });
        return;
      }
      stopConfirm.set(null);
      attached.set(null);
      service.set("stopped");
      void refreshSidecar();
    } catch (err) {
      service.set("running");
      error.set(errorMessage(err));
    }
  }

  /** Starts the daemon again after a stop; the next welcome marks it running. */
  async function startService(): Promise<void> {
    service.set("starting");
    error.set(null);
    try {
      await deps.reconnect();
    } catch (err) {
      connectFailed(errorMessage(err));
    }
  }

  /** Spawning or reaching the daemon failed. */
  function connectFailed(message: string): void {
    if (service() === "starting") {
      service.set("stopped");
      error.set(message);
    }
  }

  return {
    run,
    attached,
    choice,
    quitDialog,
    quitting,
    service,
    stopConfirm,
    sidecar,
    error,
    bindClient,
    refreshSidecar,
    requestQuit,
    answerQuit,
    setChoice,
    requestStopService,
    confirmStopService: () => stopService(true),
    cancelStopService: () => stopConfirm.set(null),
    startService,
    connectFailed,
    dismissAttached: () => attached.set(null),
  };
}

export type BackgroundSession = ReturnType<typeof createBackgroundSession>;
