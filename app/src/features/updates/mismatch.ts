import { signal } from "nsh";
import { PROTOCOL_VERSION, errorMessage, type DaemonClient } from "../../api";
import type { MaintenanceDaemon, MaintenanceStatus } from "../../generated";

export const REMOTE_MISMATCH_TEXT =
  "Update the daemon on that device (it updates itself when idle, or run `kas update` there).";

/** What the app tells the user when it and the daemon speak different protocols. */
export type MismatchState =
  | { readonly kind: "none" }
  /** The daemon is older: the app can update it through the maintenance session. */
  | {
      readonly kind: "daemon_older";
      readonly daemon: MaintenanceDaemon;
      readonly offer: MaintenanceStatus | null;
      readonly working: boolean;
      readonly error: string | null;
    }
  /** The daemon is newer: the app has to update itself. */
  | { readonly kind: "daemon_newer"; readonly daemon: MaintenanceDaemon }
  /** The daemon sent no maintenance hello (an older build). */
  | { readonly kind: "unknown" };

export type MismatchControllerOptions = {
  /** Installs the app's own update and restarts. */
  readonly updateApp: () => Promise<void>;
  readonly appProtocol?: number;
};

/**
 * Drives the version-mismatch flow of the local daemon: read the hello, compare
 * protocols, and either update the daemon (maintenance session) or the app.
 */
export function createMismatchController(options: MismatchControllerOptions) {
  const state = signal<MismatchState>({ kind: "none" });
  const appProtocol = options.appProtocol ?? PROTOCOL_VERSION;
  let client: DaemonClient | null = null;

  function patch(change: { working?: boolean; error?: string | null; offer?: MaintenanceStatus | null }): void {
    const current = state();
    if (current.kind === "daemon_older") {
      state.set({ ...current, ...change });
    }
  }

  /** Call when the daemon rejected the hello for a protocol mismatch. */
  async function begin(target: DaemonClient): Promise<void> {
    client = target;
    const daemon = await target.maintenance.hello();
    if (target !== client) {
      return;
    }
    if (daemon == null) {
      state.set({ kind: "unknown" });
      return;
    }
    if (daemon.server_protocol >= appProtocol) {
      state.set({ kind: "daemon_newer", daemon });
      return;
    }
    state.set({ kind: "daemon_older", daemon, offer: null, working: true, error: null });
    try {
      let offer = await target.maintenance.status();
      if (offer.available == null && offer.phase !== "downloading") {
        offer = await target.maintenance.check();
      }
      patch({ offer, working: false });
    } catch (caught) {
      patch({ working: false, error: errorMessage(caught) });
    }
  }

  /** "Update daemon": applies through the maintenance session; the client reconnects by itself. */
  async function updateDaemon(): Promise<void> {
    const current = state();
    if (current.kind !== "daemon_older" || client == null || current.working) {
      return;
    }
    const version = current.offer?.available;
    if (version == null) {
      patch({ error: "No update is available for this device yet." });
      return;
    }
    patch({ working: true, error: null });
    try {
      patch({ offer: await client.maintenance.apply(version) });
    } catch (caught) {
      patch({ working: false, error: errorMessage(caught) });
    }
  }

  /** Call after a welcome: the protocols match again. */
  function clear(): void {
    client = null;
    state.set({ kind: "none" });
  }

  return { state, begin, updateDaemon, updateApp: options.updateApp, clear };
}

export type MismatchController = ReturnType<typeof createMismatchController>;

/** One mismatch flow per remote device, created on first use (the sidecar relays maintenance frames). */
export function createRemoteMismatches(options: MismatchControllerOptions) {
  const controllers = new Map<string, MismatchController>();
  function of(device: string): MismatchController {
    let found = controllers.get(device);
    if (found == null) {
      found = createMismatchController(options);
      controllers.set(device, found);
    }
    return found;
  }
  return {
    of,
    begin: (device: string, client: DaemonClient) => of(device).begin(client),
    clear: (device: string) => of(device).clear(),
  };
}

export type RemoteMismatches = ReturnType<typeof createRemoteMismatches>;
