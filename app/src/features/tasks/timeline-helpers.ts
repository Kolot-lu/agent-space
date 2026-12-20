import type { TimelineEntry, TimelineLane } from "../../generated";
import { formatClockHm } from "../../ui";

/** Lane order matches the wire enum. */
export const TIMELINE_LANES: readonly TimelineLane[] = [
  "turn",
  "tool_call",
  "command",
  "message",
  "checkpoint",
  "review",
];

export const LANE_LABELS: Record<TimelineLane, string> = {
  turn: "Turns",
  tool_call: "Tool calls",
  command: "Commands",
  message: "Messages",
  checkpoint: "Checkpoints",
  review: "Review",
};

/** Status / kind token classes for each lane bar. */
export const LANE_BAR_CLASS: Record<TimelineLane, string> = {
  turn: "bg-s-run",
  tool_call: "bg-fg-3",
  command: "bg-s-pause",
  message: "bg-s-wait",
  checkpoint: "bg-s-done",
  review: "bg-accent",
};

export const MIN_BAR_PX = 4;
export const RULER_TICKS = 5;

export type ReplaySpeed = 1 | 4 | 16;

export const REPLAY_SPEEDS: readonly ReplaySpeed[] = [1, 4, 16];

export {
  COMPRESSED_GAP_MS,
  GAP_THRESHOLD_MS,
  PLAY_TICK_MS,
  buildPlayMap,
  entryIndexAtPlayhead,
  neighborEntryIndex,
  playMapDuration,
  playTimeToTaskTime,
  taskTimeToPlayTime,
} from "./timeline-play";
export type { PlaySegment } from "./timeline-play";

/**
 * Maps a timestamp onto 0..100 of the `from..to` window.
 */
export function timeToPercent(at: number, from: number, to: number): number {
  const span = to - from;
  if (span <= 0) {
    return 0;
  }
  const raw = ((at - from) / span) * 100;
  if (raw < 0) {
    return 0;
  }
  if (raw > 100) {
    return 100;
  }
  return raw;
}

/**
 * Width of a bar in percent, at least `MIN_BAR_PX` on the track.
 */
export function barWidthPercent(args: {
  readonly at: number;
  readonly until: number | null;
  readonly from: number;
  readonly to: number;
  readonly trackWidthPx: number;
}): number {
  const end = args.until != null && args.until > args.at ? args.until : args.at;
  const startPct = timeToPercent(args.at, args.from, args.to);
  const endPct = timeToPercent(end, args.from, args.to);
  const raw = Math.max(0, endPct - startPct);
  if (args.trackWidthPx <= 0) {
    return raw;
  }
  const minPct = (MIN_BAR_PX / args.trackWidthPx) * 100;
  return Math.max(raw, minPct);
}

/**
 * Five ruler labels across `from..to`. Adds a date when the span crosses midnight.
 */
export function rulerTickLabels(from: number, to: number): string[] {
  const span = Math.max(0, to - from);
  const crossesMidnight = localDayKey(from) !== localDayKey(to);
  const labels: string[] = [];
  for (let i = 0; i < RULER_TICKS; i += 1) {
    const at = from + (span * i) / (RULER_TICKS - 1);
    labels.push(formatTick(at, crossesMidnight));
  }
  return labels;
}

/** Accessible name: `<lane>: <title>, <time>`. */
export function barAccessibilityLabel(
  entry: TimelineEntry,
): string {
  return `${LANE_LABELS[entry.lane]}: ${entry.title}, ${formatClockHm(entry.at)}`;
}

function formatTick(at: number, withDate: boolean): string {
  const time = formatClockHm(at);
  if (!withDate) {
    return time;
  }
  const date = new Date(at);
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${month}-${day} ${time}`;
}

function localDayKey(at: number): string {
  const date = new Date(at);
  return `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
}
