import { cleanup, computed, effect, signal, untracked } from "nsh";
import { errorMessage, tailAllEvents, type DaemonClient } from "../../api";
import type { AgentEvent, AgentId, Event } from "../../generated";
import { mergeAgentEvents } from "./merge-events";
import { EMPTY_TRANSCRIPT, createTranscriptLog, type Transcript } from "./transcript/log";
import { createPacer } from "./transcript/pace";

/** Shortest time between two redraws of a transcript while events stream in. */
const REDRAW_MS = 50;

/**
 * One agent's timeline for the Feed and the agent page: paged history, then live events.
 * Live events that arrive before the history are kept and merged by seq. It starts over for
 * another agent or a replaced client, and follows both by value: a saved agent is a new
 * object with the same id. Call from a component body.
 */
export function createAgentTranscript(options: {
  readonly client: () => DaemonClient;
  readonly agentId: () => AgentId | null;
  /** The shown timeline was dropped to load another one. */
  readonly onReset?: () => void;
  /** A live event finished a turn. */
  readonly onTurnFinished?: () => void;
}) {
  const transcript = signal<Transcript>(EMPTY_TRANSCRIPT);
  const historyReady = signal(false);
  const loadError = signal<string | null>(null);
  const shownAgent = computed(options.agentId);
  const shownClient = computed(options.client);

  effect(() => {
    const agentId = shownAgent();
    const client = shownClient();
    const log = createTranscriptLog();
    const redraw = createPacer(() => transcript.set(log.snapshot()), REDRAW_MS);
    /** Live events that wait for the history. */
    let early: AgentEvent[] | null = [];
    let cancelled = false;
    // Reset and load after this run: the effect must not write signals itself.
    queueMicrotask(() => {
      if (cancelled) {
        return;
      }
      transcript.set(EMPTY_TRANSCRIPT);
      historyReady.set(false);
      loadError.set(null);
      untracked(() => options.onReset?.());
      if (agentId != null) {
        void load(agentId);
      }
    });

    function show(history: readonly AgentEvent[]): void {
      log.reset(mergeAgentEvents(history, early ?? []));
      early = null;
      transcript.set(log.snapshot());
      historyReady.set(true);
    }

    async function load(agent: AgentId): Promise<void> {
      try {
        const history = await tailAllEvents(client, agent);
        if (!cancelled) {
          show(history);
        }
      } catch (err) {
        if (!cancelled) {
          loadError.set(errorMessage(err));
          show([]);
        }
      }
    }

    const unsubscribe = client.subscribe((event: Event) => {
      if (event.type !== "agent_event_appended" || event.event.agent_id !== agentId) {
        return;
      }
      if (early != null) {
        early.push(event.event);
        return;
      }
      if (log.add(event.event)) {
        redraw.request();
      }
      if (event.event.kind.type === "turn_finished") {
        untracked(() => options.onTurnFinished?.());
      }
    });

    cleanup(() => {
      cancelled = true;
      redraw.cancel();
      unsubscribe();
    });
  });

  return {
    transcript: () => transcript(),
    ready: (): boolean => shownAgent() == null || historyReady(),
    error: (): string | null => loadError(),
  };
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
