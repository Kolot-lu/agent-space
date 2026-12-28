import { signal } from "nsh";
import {
  errorMessage,
  getSessionSlots,
  runSessionCommand,
  type DaemonClient,
  type SessionAgentCommand,
} from "../../api";
import type { Agent, AgentId, Event, SessionSlots } from "../../generated";

/**
 * Device-wide agent session slots: live count, cap, the start queue, asleep agents.
 * Loads when bound to a client and refetches on `session_slots_changed` (and preview
 * changes, which decide who is kept awake).
 */
export function createSessionsStore() {
  const slots = signal<SessionSlots | null>(null);
  const error = signal<string | null>(null);
  let clientRef: DaemonClient | null = null;
  let unsub: (() => void) | null = null;

  function onEvent(event: Event): void {
    if (event.type === "session_slots_changed" || event.type === "preview_servers_changed") {
      void refresh();
    }
  }

  async function refresh(): Promise<void> {
    const client = clientRef;
    if (client == null) {
      return;
    }
    try {
      const next = await getSessionSlots(client);
      if (clientRef !== client) {
        return;
      }
      slots.set(next);
      error.set(null);
    } catch (err) {
      error.set(errorMessage(err));
    }
  }

  function detach(): void {
    unsub?.();
    unsub = null;
    clientRef = null;
  }

  async function load(client: DaemonClient): Promise<void> {
    detach();
    clientRef = client;
    unsub = client.subscribe(onEvent);
    await refresh();
  }

  /** 1-based position of `agent` in the start queue, or `null`. */
  function queuePosition(agent: AgentId): number | null {
    const index = slots()?.queued.findIndex((start) => start.agent === agent) ?? -1;
    return index >= 0 ? index + 1 : null;
  }

  function isKeptAwake(agent: AgentId): boolean {
    return slots()?.kept_awake.includes(agent) ?? false;
  }

  /** Waiting on a provider limit with its session closed. */
  function isLimitAsleep(agent: AgentId): boolean {
    return slots()?.asleep_with_limit.includes(agent) ?? false;
  }

  /** Sleep / wake / start-now for one agent; the agent update arrives as `agent_saved`. */
  async function run(type: SessionAgentCommand, agent: AgentId): Promise<Agent> {
    const client = clientRef;
    if (client == null) {
      throw new Error("daemon unreachable");
    }
    return runSessionCommand(client, type, agent);
  }

  /** Test / harness seed without a live daemon. */
  function seed(next: SessionSlots | null, client?: DaemonClient): void {
    slots.set(next);
    if (client != null) {
      clientRef = client;
    }
  }

  function clear(): void {
    detach();
    slots.set(null);
    error.set(null);
  }

  return {
    clear,
    slots,
    error,
    load,
    refresh,
    queuePosition,
    isKeptAwake,
    isLimitAsleep,
    run,
    seed,
    dispose: detach,
  };
}

export type SessionsStore = ReturnType<typeof createSessionsStore>;

/** What the device-wide session slots say about one agent. */
export type AgentSessionFacts = {
  readonly queuePosition: number | null;
  readonly limitAsleep: boolean;
  readonly keptAwake: boolean;
};

/** Session facts of `agent`, or `undefined` without a sessions store. */
export function agentSessionFacts(
  store: SessionsStore | undefined,
  agent: AgentId,
): AgentSessionFacts | undefined {
  if (store == null) {
    return undefined;
  }
  return {
    queuePosition: store.queuePosition(agent),
    limitAsleep: store.isLimitAsleep(agent),
    keptAwake: store.isKeptAwake(agent),
  };
}
