import type { TimelineEntry } from "../../generated";

export const GAP_THRESHOLD_MS = 2 * 60 * 1000;
export const COMPRESSED_GAP_MS = 2_000;
export const PLAY_TICK_MS = 50;

export type PlaySegment = {
  readonly taskStart: number;
  readonly taskEnd: number;
  readonly playStart: number;
  readonly playEnd: number;
};

/**
 * Play clock that keeps real durations and shrinks idle gaps over two minutes.
 */
export function buildPlayMap(
  from: number,
  to: number,
  entries: readonly TimelineEntry[],
): PlaySegment[] {
  if (to <= from) {
    return [];
  }
  const occupied = mergeOccupied(entries, from, to);
  const segments: PlaySegment[] = [];
  let cursor = from;
  let play = 0;
  for (const span of occupied) {
    if (span.start > cursor) {
      const next = pushGap(segments, cursor, span.start, play);
      play = next;
    }
    const start = Math.max(span.start, cursor);
    const end = Math.min(span.end, to);
    if (end > start) {
      const duration = end - start;
      segments.push({
        taskStart: start,
        taskEnd: end,
        playStart: play,
        playEnd: play + duration,
      });
      play += duration;
      cursor = end;
    }
  }
  if (cursor < to) {
    pushGap(segments, cursor, to, play);
  }
  return segments;
}

/** Compressed play-clock length of a map. */
export function playMapDuration(map: readonly PlaySegment[]): number {
  const last = map[map.length - 1];
  return last == null ? 0 : last.playEnd;
}

/** Task time for a play-clock position. */
export function playTimeToTaskTime(
  map: readonly PlaySegment[],
  playTime: number,
): number {
  if (map.length === 0) {
    return 0;
  }
  const first = map[0]!;
  if (playTime <= first.playStart) {
    return first.taskStart;
  }
  for (const segment of map) {
    if (playTime <= segment.playEnd) {
      const playSpan = segment.playEnd - segment.playStart;
      if (playSpan <= 0) {
        return segment.taskEnd;
      }
      const ratio = (playTime - segment.playStart) / playSpan;
      return segment.taskStart + ratio * (segment.taskEnd - segment.taskStart);
    }
  }
  return map[map.length - 1]!.taskEnd;
}

/** Play-clock position for a task time. */
export function taskTimeToPlayTime(
  map: readonly PlaySegment[],
  taskTime: number,
): number {
  if (map.length === 0) {
    return 0;
  }
  const first = map[0]!;
  if (taskTime <= first.taskStart) {
    return first.playStart;
  }
  for (const segment of map) {
    if (taskTime <= segment.taskEnd) {
      const taskSpan = segment.taskEnd - segment.taskStart;
      if (taskSpan <= 0) {
        return segment.playEnd;
      }
      const ratio = (taskTime - segment.taskStart) / taskSpan;
      return segment.playStart + ratio * (segment.playEnd - segment.playStart);
    }
  }
  return map[map.length - 1]!.playEnd;
}

/**
 * Entry under the playhead, or the latest one that started at or before it.
 */
export function entryIndexAtPlayhead(
  entries: readonly TimelineEntry[],
  playhead: number,
): number | null {
  let best: number | null = null;
  for (let i = 0; i < entries.length; i += 1) {
    const entry = entries[i]!;
    if (entry.at > playhead) {
      continue;
    }
    if (best == null) {
      best = i;
      continue;
    }
    const current = entries[best]!;
    const covers = entryCovers(entry, playhead);
    const currentCovers = entryCovers(current, playhead);
    if (covers && !currentCovers) {
      best = i;
      continue;
    }
    if (
      covers === currentCovers &&
      (entry.at > current.at || (entry.at === current.at && i > best))
    ) {
      best = i;
    }
  }
  return best;
}

/** Previous or next entry index, clamped to the list. */
export function neighborEntryIndex(
  count: number,
  current: number | null,
  delta: -1 | 1,
): number | null {
  if (count <= 0) {
    return null;
  }
  if (current == null) {
    return delta > 0 ? 0 : count - 1;
  }
  const next = current + delta;
  if (next < 0) {
    return 0;
  }
  if (next >= count) {
    return count - 1;
  }
  return next;
}

function entryCovers(entry: TimelineEntry, playhead: number): boolean {
  const end =
    entry.until != null && entry.until > entry.at ? entry.until : entry.at;
  return entry.at <= playhead && playhead <= end;
}

function mergeOccupied(
  entries: readonly TimelineEntry[],
  from: number,
  to: number,
): { start: number; end: number }[] {
  const raw = entries
    .map((entry) => ({
      start: Math.max(from, entry.at),
      end: Math.min(
        to,
        entry.until != null && entry.until > entry.at ? entry.until : entry.at,
      ),
    }))
    .filter((span) => span.end >= span.start)
    .sort((a, b) => a.start - b.start);
  const merged: { start: number; end: number }[] = [];
  for (const span of raw) {
    const last = merged[merged.length - 1];
    if (last == null || span.start > last.end) {
      merged.push({ start: span.start, end: span.end });
    } else if (span.end > last.end) {
      last.end = span.end;
    }
  }
  return merged;
}

function pushGap(
  segments: PlaySegment[],
  start: number,
  end: number,
  play: number,
): number {
  const duration = end - start;
  if (duration <= 0) {
    return play;
  }
  const playDuration =
    duration > GAP_THRESHOLD_MS ? COMPRESSED_GAP_MS : duration;
  segments.push({
    taskStart: start,
    taskEnd: end,
    playStart: play,
    playEnd: play + playDuration,
  });
  return play + playDuration;
}
