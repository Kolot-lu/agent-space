import type { DaemonClient, ProjectIconCache } from "../api";
import type { createCommandsStore } from "../features/commands";
import type { createGitSetupStore, createProviderSetupStore } from "../features/providers";
import type { SessionsStore } from "../features/sessions";
import type { Event } from "../generated";
import type { DeviceIconCaches } from "./device-icon-caches";
import type { createAccountUsageSession } from "./account-usage-session";
import { LOCAL_DEVICE } from "./devices/model";
import type { createLimitsSession } from "./limits-session";
import type { createUsageSession } from "./usage-session";

type Box<T> = { (): T; set: (value: T) => void };

export type ClientBindingDeps = {
  readonly iconCache: Box<ProjectIconCache | null>;
  readonly icons: DeviceIconCaches;
  readonly providerSetup: ReturnType<typeof createProviderSetupStore>;
  readonly gitSetup: ReturnType<typeof createGitSetupStore>;
  readonly commands: ReturnType<typeof createCommandsStore>;
  readonly sessions: SessionsStore;
  readonly limits: ReturnType<typeof createLimitsSession>;
  readonly accountUsage: ReturnType<typeof createAccountUsageSession>;
  readonly usage: ReturnType<typeof createUsageSession>;
  /** Project list events for the bound client. */
  readonly onEvent: (event: Event, client: DaemonClient) => void;
};

/**
 * Points the device-wide stores (icons, providers, commands, sessions, limits, usage) at one
 * daemon client. Called for this device's client and again when another device's
 * project is opened.
 */
export function createClientBinding(deps: ClientBindingDeps) {
  let unbindEvents: (() => void) | null = null;
  let bound: DaemonClient | null = null;

  function bind(client: DaemonClient): void {
    if (bound === client) {
      return;
    }
    bound = client;
    unbindEvents?.();
    // Also the way back after a reconnect: icons that failed are asked for again.
    deps.icons.reconnected(client.device ?? LOCAL_DEVICE);
    deps.iconCache.set(deps.icons.view());
    unbindEvents = client.subscribe((event) => deps.onEvent(event, client));
    void deps.providerSetup.load(client);
    void deps.gitSetup.load(client);
    void deps.commands.loadAll(client);
    void deps.sessions.load(client);
    void deps.limits.load(client);
    void deps.accountUsage.load(client);
    void deps.usage.load(client);
  }

  /** Forget the bound client so the next `bind` runs again (after a reconnect). */
  function reset(): void {
    bound = null;
  }

  return { bind, reset, current: () => bound };
}
