import { cleanup, computed, effect, signal, untracked } from "nsh";
import {
  createLastRead,
  errorMessage,
  linkUp,
  tailAllEvents,
  watchLink,
  type DaemonClient,
} from "../../api";
import type { AgentEvent, AgentId, Event } from "../../generated";
import { mergeAgentEvents } from "./merge-events";
import { EMPTY_TRANSCRIPT, createTranscriptLog, type Transcript } from "./transcript/log";
import { createPacer } from "./transcript/pace";

/** Shortest time between two redraws of a transcript while events stream in. */
const REDRAW_MS = 50;

const lastTimeline = createLastRead<AgentEvent[]>();

/**
 * One agent's timeline for the Feed and the agent page: paged history, then live events.
 * Live events that arrive before the history are kept and merged by seq. It starts over for
 * another agent or a replaced client, and follows both by value: a saved agent is a new
 * object with the same id. A lost link that returns reads the history again, keeping what
 * is shown. Call from a component body.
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
  const link = watchLink(shownClient);
  /** The agent and client of the timeline on screen. */
  let shown: { agent: AgentId | null; client: DaemonClient } | null = null;

  effect(() => {
    const agentId = shownAgent();
    const client = shownClient();
    link.returns();
    const again = shown?.agent === agentId && shown.client === client;
    shown = { agent: agentId, client };
    /** Every event read so far, live ones included. */
    let known = agentId == null ? [] : (lastTimeline.get(client, agentId) ?? []);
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
      loadError.set(null);
      if (!again) {
        if (known.length > 0) {
          log.reset(known);
          transcript.set(log.snapshot());
        } else {
          transcript.set(EMPTY_TRANSCRIPT);
        }
        historyReady.set(known.length > 0);
        untracked(() => options.onReset?.());
      }
      if (agentId != null) {
        void load(agentId);
      }
    });

    function show(history: readonly AgentEvent[]): void {
      known = mergeAgentEvents(history, early ?? []);
      if (agentId != null) {
        lastTimeline.set(client, agentId, known);
      }
      log.reset(known);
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
        if (cancelled) {
          return;
        }
        // While the link is down the banner says so, and the history is read on its return.
        if (linkUp(client)) {
          loadError.set(errorMessage(err));
        }
        show(known);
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
        known.push(event.event);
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
