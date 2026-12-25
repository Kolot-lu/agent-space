import { cleanup, effect, signal, untracked } from "nsh";
import {
  errorMessage,
  tailAllEvents,
  type DaemonClient,
} from "../../../api";
import type { AgentEvent, AgentId, Event } from "../../../generated";
import { appendLiveEvent, mergeAgentEvents } from "../merge-events";

/**
 * Coordinator chat events for the Feed: paged history plus live appends.
 * Status-only coordinator updates must not drop the live buffer.
 */
export function createFeedActivity(options: {
  readonly client: () => DaemonClient;
  readonly coordinatorId: () => AgentId | null;
}) {
  const history = signal<AgentEvent[]>([]);
  const live = signal<AgentEvent[]>([]);
  const historyReady = signal(false);
  const loadError = signal<string | null>(null);
  let boundId: AgentId | null | undefined = undefined;
  let loadGen = 0;

  async function loadHistory(
    client: DaemonClient,
    agentId: AgentId,
  ): Promise<void> {
    const gen = ++loadGen;
    try {
      const loaded = await tailAllEvents(client, agentId);
      if (gen !== loadGen) {
        return;
      }
      history.set(loaded);
      historyReady.set(true);
    } catch (err) {
      if (gen !== loadGen) {
        return;
      }
      loadError.set(errorMessage(err));
      historyReady.set(true);
    }
  }

  effect(() => {
    const agentId = options.coordinatorId();
    const client = untracked(() => options.client());
    // Reset and load after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (agentId === boundId) {
        return;
      }
      boundId = agentId;
      loadGen += 1;
      history.set([]);
      live.set([]);
      loadError.set(null);
      if (agentId == null) {
        historyReady.set(true);
      } else {
        historyReady.set(false);
        void loadHistory(client, agentId);
      }
    });
    if (agentId == null) {
      return;
    }
    const unsubscribe = client.subscribe((event: Event) => {
      if (event.type !== "agent_event_appended") {
        return;
      }
      if (event.event.agent_id !== agentId) {
        return;
      }
      live.set(appendLiveEvent(untracked(() => live()), event.event));
    });
    cleanup(() => unsubscribe());
  });

  const events = (): AgentEvent[] =>
    mergeAgentEvents(history(), live());

  const ready = (): boolean =>
    options.coordinatorId() == null || historyReady();

  const error = (): string | null => loadError();

  return { events, ready, error };
}

/**
 * Adds or removes `id` from a set of expanded output rows.
 */
export function toggleExpandedId(
  current: ReadonlySet<string>,
  id: string,
): Set<string> {
  const next = new Set(current);
  if (next.has(id)) {
    next.delete(id);
  } else {
    next.add(id);
  }
  return next;
}
