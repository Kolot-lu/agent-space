import {
  cleanup,
  effect,
  resource,
  signal,
  untracked,
} from "nsh";
import {
  errorMessage,
  tailAllEvents,
  type DaemonClient,
} from "../../../api";
import type { AgentEvent, AgentId, Event } from "../../../generated";
import { appendLiveEvent, mergeAgentEvents } from "../merge-events";

/**
 * Coordinator chat events for the Feed: paged history plus live appends.
 */
export function createFeedActivity(options: {
  readonly client: () => DaemonClient;
  readonly coordinatorId: () => AgentId | null;
}) {
  const live = signal<AgentEvent[]>([]);
  const history = resource(
    () => options.coordinatorId(),
    async (agentId) => {
      if (agentId == null) {
        return [] as AgentEvent[];
      }
      return tailAllEvents(untracked(() => options.client()), agentId);
    },
  );

  effect(() => {
    const agentId = options.coordinatorId();
    const client = untracked(() => options.client());
    live.set([]);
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
    mergeAgentEvents(history() ?? [], live());

  const ready = (): boolean =>
    options.coordinatorId() == null ||
    history.state() === "ready" ||
    history.state() === "errored";

  const error = (): string | null => {
    const err = history.error();
    return err == null ? null : errorMessage(err);
  };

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
