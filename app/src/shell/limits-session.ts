import { signal } from "nsh";
import { errorMessage, listLimits, type DaemonClient } from "../api";
import type { AgentId, Event, LimitState } from "../generated";
import { createDaemonBinding } from "./daemon-binding";

const POLL_MS = 60_000;

/**
 * Device-wide provider limits for the top bar and agent detail.
 * Loads on connect, refreshes on waiting_limit transitions, and polls once a
 * minute while any limit is active (relative "in N min" text).
 */
export function createLimitsSession() {
  const limits = signal<LimitState[]>([]);
  const nowMs = signal(Date.now());
  const error = signal<string | null>(null);
  let pollTimer: ReturnType<typeof setInterval> | null = null;
  const statusByAgent = new Map<AgentId, string>();
  const binding = createDaemonBinding(onEvent);

  function stopPoll(): void {
    if (pollTimer != null) {
      clearInterval(pollTimer);
      pollTimer = null;
    }
  }

  function syncPoll(): void {
    const active = limits().length > 0;
    if (active && pollTimer == null) {
      pollTimer = setInterval(() => {
        nowMs.set(Date.now());
        void refresh();
      }, POLL_MS);
      return;
    }
    if (!active) {
      stopPoll();
    }
  }

  async function refresh(): Promise<void> {
    const client = binding.client();
    if (client == null) {
      return;
    }
    try {
      const next = await listLimits(client);
      if (binding.client() !== client) {
        return;
      }
      limits.set(next);
      error.set(null);
      nowMs.set(Date.now());
      syncPoll();
    } catch (err) {
      error.set(errorMessage(err));
    }
  }

  function onEvent(event: Event): void {
    if (event.type !== "agent_saved") {
      return;
    }
    const nextType = event.agent.status.type;
    const prevType = statusByAgent.get(event.agent.id);
    statusByAgent.set(event.agent.id, nextType);
    const crossed =
      prevType === "waiting_limit" || nextType === "waiting_limit";
    if (crossed && prevType !== nextType) {
      void refresh();
    }
  }

  function detach(): void {
    binding.detach();
    stopPoll();
  }

  async function load(client: DaemonClient): Promise<void> {
    detach();
    await binding.load(client, refresh);
  }

  function firstAgentId(provider: string): AgentId | null {
    const match = limits().find((limit) => limit.provider === provider);
    return match?.agents[0] ?? null;
  }

  /** Test / harness seed without a live daemon. */
  function seed(next: readonly LimitState[]): void {
    limits.set([...next]);
    nowMs.set(Date.now());
    syncPoll();
  }

  function clear(): void {
    detach();
    limits.set([]);
    statusByAgent.clear();
    error.set(null);
  }

  return {
    clear,
    limits,
    nowMs,
    error,
    load,
    refresh,
    firstAgentId,
    seed,
    dispose: detach,
  };
}

export type LimitsSession = ReturnType<typeof createLimitsSession>;
