import { signal } from "nsh";
import {
  errorMessage,
  isBusyAgentStatus,
  type DaemonClient,
  type EnsureDaemonResult,
} from "../../api";
import type { Agent, AgentId, Event } from "../../generated";
import { createIdleWatch, type IdleWatchScheduler } from "./idle-watch";
import {
  beginRestartPhase,
  phaseFromEnsureResult,
  restartFailedPhase,
  showsOutdatedBanner,
  type OutdatedDaemonPhase,
} from "./phase";
import {
  defaultRestartFlowApis,
  listAllAgents,
  restartReadiness,
  stopBusyAgents,
  type RestartFlowApis,
} from "./restart-flow";

export type OutdatedDaemonControllerOptions = {
  /**
   * Re-run `session-connect` (which calls `ensureDaemonRunning`); `forceShutdown` once the user
   * confirmed stopping the outdated daemon's work.
   */
  readonly reconnect: (connect?: { readonly forceShutdown?: boolean }) => void | Promise<void>;
  readonly getClient: () => DaemonClient | null;
  readonly apis?: RestartFlowApis;
  readonly debounceMs?: number;
  readonly schedule?: IdleWatchScheduler;
};

/**
 * Owns outdated-daemon banner state, idle auto-restart, and Restart now.
 * Restart always goes through `reconnect` → `connectDaemon` → `onEnsureResult`.
 */
export function createOutdatedDaemonController(
  options: OutdatedDaemonControllerOptions,
) {
  const phase = signal<OutdatedDaemonPhase>({ kind: "up_to_date" });
  const confirmOpen = signal(false);
  const statuses = new Map<AgentId, Agent["status"]>();
  let unbindEvents: (() => void) | null = null;
  let watchClient: DaemonClient | null = null;
  let restartInFlight = false;
  /** Checks or restarts that failed in a row; each one delays the next automatic attempt. */
  let failures = 0;
  let disposed = false;
  const apis = options.apis ?? defaultRestartFlowApis();

  const idleWatch = createIdleWatch({
    debounceMs: options.debounceMs,
    schedule: options.schedule,
    failures: () => failures,
    onIdle: () => {
      void restartWhenFree();
    },
  });

  function anyBusy(): boolean {
    for (const status of statuses.values()) {
      if (isBusyAgentStatus(status)) {
        return true;
      }
    }
    return false;
  }

  function syncIdleWatch(): void {
    if (
      !showsOutdatedBanner(phase()) ||
      restartInFlight ||
      phase().kind === "restarting"
    ) {
      idleWatch.dispose();
      return;
    }
    idleWatch.noteAnyBusy(anyBusy());
  }

  /**
   * Restarts only when the daemon has no pending work (or is gone). A reconnect it would
   * answer with `busy` achieves nothing.
   */
  async function restartWhenFree(): Promise<void> {
    const client = options.getClient();
    const readiness = client == null ? "free" : await restartReadiness(client, apis);
    if (disposed || restartInFlight || !showsOutdatedBanner(phase())) {
      return;
    }
    if (readiness === "free" && !anyBusy()) {
      await runRestart({ stopBusy: false });
      return;
    }
    if (readiness === "working") {
      failures = 0;
    } else if (readiness === "unknown") {
      failures += 1;
    }
    syncIdleWatch();
  }

  function applyAgent(agent: Agent): void {
    statuses.set(agent.id, agent.status);
    syncIdleWatch();
  }

  function removeAgent(id: AgentId): void {
    statuses.delete(id);
    syncIdleWatch();
  }

  function onEvent(event: Event): void {
    if (event.type === "agent_saved") {
      applyAgent(event.agent);
      return;
    }
    if (event.type === "agent_deleted") {
      removeAgent(event.id);
    }
  }

  function stopWatching(): void {
    unbindEvents?.();
    unbindEvents = null;
    watchClient = null;
    statuses.clear();
    idleWatch.dispose();
  }

  async function seedFromClient(client: DaemonClient): Promise<void> {
    try {
      const agents = await listAllAgents(client, apis);
      for (const agent of agents) {
        statuses.set(agent.id, agent.status);
      }
    } catch {
      // Events still drive the watch if the snapshot fails.
    }
    syncIdleWatch();
  }

  /**
   * Stores the `ensureDaemon` result for the banner.
   * After a restart attempt, `outdated_busy` keeps the banner with an inline error.
   */
  function applyEnsureResult(result: EnsureDaemonResult): void {
    const wasRestarting = restartInFlight || phase().kind === "restarting";
    const refused = result.kind === "outdated_busy" || result.kind === "unanswered";
    if (refused && wasRestarting) {
      failures += 1;
      phase.set(
        restartFailedPhase(
          "Daemon is still busy and could not restart. Try again when agents finish.",
        ),
      );
      restartInFlight = false;
      const client = options.getClient();
      if (client != null) {
        bindClient(client);
      } else {
        syncIdleWatch();
      }
      return;
    }
    // An unanswered daemon tells nothing new: the banner stays as it is.
    const next = result.kind === "unanswered" ? phase() : phaseFromEnsureResult(result);
    phase.set(next);
    restartInFlight = false;
    if (next.kind === "up_to_date") {
      failures = 0;
      stopWatching();
      return;
    }
    const client = options.getClient();
    if (client != null) {
      bindClient(client);
    }
  }

  /** Connect/`ensureDaemon` threw; leave restarting and keep the banner. */
  function applyConnectFailed(message: string): void {
    failures += 1;
    phase.set(restartFailedPhase(message));
    restartInFlight = false;
    const client = options.getClient();
    if (client != null) {
      bindClient(client);
    } else {
      syncIdleWatch();
    }
  }

  /** Subscribe to agent status while the daemon stays outdated. */
  function bindClient(client: DaemonClient): void {
    if (!showsOutdatedBanner(phase())) {
      return;
    }
    if (watchClient === client && unbindEvents != null) {
      void seedFromClient(client);
      return;
    }
    unbindEvents?.();
    watchClient = client;
    unbindEvents = client.subscribe(onEvent);
    void seedFromClient(client);
  }

  function openConfirm(): void {
    if (phase().kind === "restarting") {
      return;
    }
    confirmOpen.set(true);
  }

  function closeConfirm(): void {
    if (phase().kind === "restarting") {
      return;
    }
    confirmOpen.set(false);
  }

  async function runRestart(opts: { stopBusy: boolean }): Promise<void> {
    if (restartInFlight) {
      return;
    }
    restartInFlight = true;
    idleWatch.dispose();
    confirmOpen.set(false);
    phase.set(beginRestartPhase());
    try {
      if (opts.stopBusy) {
        const client = options.getClient();
        if (client == null) {
          throw new Error("daemon unreachable");
        }
        await stopBusyAgents(client, apis);
      }
      await options.reconnect(opts.stopBusy ? { forceShutdown: true } : undefined);
    } catch (error) {
      applyConnectFailed(errorMessage(error));
      return;
    }
    if (phase().kind === "restarting") {
      applyConnectFailed("Daemon reconnect did not finish.");
    }
  }

  function confirmRestartNow(): void {
    void runRestart({ stopBusy: true });
  }

  function dispose(): void {
    disposed = true;
    stopWatching();
  }

  return {
    phase,
    confirmOpen,
    showsBanner: () => showsOutdatedBanner(phase()),
    isRestarting: () => phase().kind === "restarting",
    errorMessage: () => {
      const current = phase();
      return current.kind === "failed" ? current.message : null;
    },
    applyEnsureResult,
    applyConnectFailed,
    bindClient,
    openConfirm,
    closeConfirm,
    confirmRestartNow,
    dispose,
  };
}

export type OutdatedDaemonController = ReturnType<
  typeof createOutdatedDaemonController
>;
