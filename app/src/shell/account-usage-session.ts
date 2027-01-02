import { signal } from "nsh";
import { listAccountUsage, type DaemonClient } from "../api";
import type { AccountUsageDto, Event } from "../generated";
import { createDaemonBinding } from "./daemon-binding";
import { createLatestRefresh } from "./latest-refresh";

/**
 * Device-wide account usage for the top-bar popover.
 * Loads on connect and refetches on `account_usage_changed` or when asked.
 */
export function createAccountUsageSession() {
  const usage = signal<AccountUsageDto[]>([]);
  const nowMs = signal(Date.now());
  const error = signal<string | null>(null);
  const binding = createDaemonBinding(onEvent);
  const latest = createLatestRefresh(binding, error);

  function refresh(): Promise<void> {
    return latest.run(listAccountUsage, (next) => {
      usage.set(next);
      nowMs.set(Date.now());
    });
  }

  function onEvent(event: Event): void {
    if (event.type === "account_usage_changed") {
      void refresh();
    }
  }

  function detach(): void {
    binding.detach();
    latest.cancel();
  }

  async function load(client: DaemonClient): Promise<void> {
    detach();
    await binding.load(client, refresh);
  }

  /** Test / harness seed without a live daemon. */
  function seed(next: readonly AccountUsageDto[]): void {
    usage.set([...next]);
    nowMs.set(Date.now());
  }

  function clear(): void {
    detach();
    usage.set([]);
    error.set(null);
  }

  return {
    clear,
    usage,
    nowMs,
    error,
    load,
    refresh,
    seed,
    dispose: detach,
  };
}

export type AccountUsageSession = ReturnType<typeof createAccountUsageSession>;
