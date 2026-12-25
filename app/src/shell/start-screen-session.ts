import { resolveStartScreen } from "../features/providers";
import type { ProviderSetupStore } from "../features/providers";
import type { ConnStatus } from "../api";
import { nshStorage, type StoragePort } from "./notifications/ports";

const WELCOME_SEEN_KEY = "kas.welcome.seen";

type Read<T> = () => T;
type Settable<T> = { (): T; set: (value: T) => void };

export type StartScreenDeps = {
  readonly screen: { (): string; set: (value: "welcome" | "projects") => void };
  readonly status: Read<ConnStatus>;
  readonly daemonMissing: Read<string | null>;
  readonly providerSetup: Pick<ProviderSetupStore, "statuses" | "loading">;
  readonly storage?: StoragePort;
  /** Loads Projects when a returning user starts with a ready provider. */
  readonly refreshProjects: () => void;
};

/**
 * Picks the first screen: the full-window welcome screen on first launch, with no
 * ready provider, or when the daemon cannot be reached; otherwise Projects.
 * `settle` re-checks on every input that can end the wait, so "starting" never sticks.
 */
export function createStartScreen(deps: StartScreenDeps) {
  const storage = deps.storage ?? nshStorage;
  let seen: boolean | null = null;

  function settle(): void {
    if (deps.screen() !== "starting") {
      return;
    }
    const status = deps.status();
    const next = resolveStartScreen({
      welcomeSeen: seen,
      statuses: deps.providerSetup.statuses(),
      loading: deps.providerSetup.loading(),
      unreachable:
        deps.daemonMissing() != null || status === "error" || status === "closed",
    });
    if (next === "welcome") {
      deps.screen.set("welcome");
    } else if (next === "projects") {
      deps.screen.set("projects");
      deps.refreshProjects();
    }
  }

  /** The same signal, re-checking the start screen after each write. */
  function observe<T>(source: Settable<T>): Settable<T> {
    const wrapped = (() => source()) as Settable<T>;
    wrapped.set = (value: T) => {
      source.set(value);
      settle();
    };
    return wrapped;
  }

  /** The welcome screen was left: do not show it again on this device. */
  function markSeen(): void {
    if (deps.screen() !== "welcome") {
      return;
    }
    seen = true;
    void storage.setItem(WELCOME_SEEN_KEY, "yes").catch(() => undefined);
  }

  function load(): void {
    Promise.resolve()
      .then(() => storage.getItem(WELCOME_SEEN_KEY))
      .then(
        (raw) => raw === "yes",
        () => false,
      )
      .then((value) => {
        seen = value;
        settle();
      });
  }

  load();
  return { settle, observe, markSeen };
}
