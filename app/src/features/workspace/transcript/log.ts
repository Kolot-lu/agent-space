import type { AgentEvent } from "../../../generated";
import { mergeAgentEvents } from "../merge-events";
import { createTranscriptBuilder } from "./build";
import type { TranscriptItem } from "./types";

/** The rows at one moment; `ats[i]` is when `items[i]` started. */
export type Transcript = {
  readonly items: readonly TranscriptItem[];
  readonly ats: readonly number[];
};

export const EMPTY_TRANSCRIPT: Transcript = { items: [], ats: [] };

/**
 * One agent's events and the rows made of them. An event newer than all the others is added
 * to the rows as they are; a late or changed one is merged and the rows are made again.
 */
export function createTranscriptLog() {
  let events: AgentEvent[] = [];
  let builder = createTranscriptBuilder();

  /** Takes events ordered by `seq` without repeats ({@link mergeAgentEvents}). */
  function reset(ordered: readonly AgentEvent[]): void {
    events = ordered.slice();
    builder = createTranscriptBuilder();
    for (const event of events) {
      builder.append(event);
    }
  }

  /** True when a row was added or changed. */
  function add(event: AgentEvent): boolean {
    const last = events[events.length - 1];
    if (last == null || event.seq > last.seq) {
      events.push(event);
      return builder.append(event);
    }
    const known = findBySeq(events, event.seq);
    if (known != null && JSON.stringify(known) === JSON.stringify(event)) {
      return false;
    }
    reset(mergeAgentEvents(events, [event]));
    return true;
  }

  const snapshot = (): Transcript => ({ items: builder.items.slice(), ats: builder.ats });

  return { reset, add, snapshot };
}

function findBySeq(events: readonly AgentEvent[], seq: number): AgentEvent | undefined {
  let low = 0;
  let high = events.length - 1;
  while (low <= high) {
    const middle = (low + high) >> 1;
    const found = events[middle]!;
    if (found.seq === seq) {
      return found;
    }
    if (found.seq < seq) {
      low = middle + 1;
    } else {
      high = middle - 1;
    }
  }
  return undefined;
}
