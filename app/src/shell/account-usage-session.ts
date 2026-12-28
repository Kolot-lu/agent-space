import { signal } from "nsh";
import {
  errorMessage,
  listAccountUsage,
  type DaemonClient,
} from "../api";
import type { AccountUsageDto, Event } from "../generated";
import { createDaemonBinding } from "./daemon-binding";

/**
 * Device-wide account usage for the top-bar popover.
 * Loads on connect and refetches on `account_usage_changed` or when asked.
 */
export function createAccountUsageSession() {
  const usage = signal<AccountUsageDto[]>([]);
  const nowMs = signal(Date.now());
  const error = signal<string | null>(null);
  let generation = 0;
  const binding = createDaemonBinding(onEvent);

  async function refresh(): Promise<void> {
    const client = binding.client();
    if (client == null) {
      return;
    }
    const token = ++generation;
    try {
      const next = await listAccountUsage(client);
      if (token !== generation) {
        return;
      }
      usage.set(next);
      error.set(null);
      nowMs.set(Date.now());
    } catch (err) {
      if (token !== generation) {
        return;
      }
      error.set(errorMessage(err));
    }
  }

  function onEvent(event: Event): void {
    if (event.type === "account_usage_changed") {
      void refresh();
    }
  }

  function detach(): void {
    binding.detach();
    generation += 1;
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
