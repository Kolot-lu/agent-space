import { expect, test } from "nsh/test";
import type { TimelineEntry } from "../../generated";
import {
  COMPRESSED_GAP_MS,
  GAP_THRESHOLD_MS,
  MIN_BAR_PX,
  barWidthPercent,
  buildPlayMap,
  entryIndexAtPlayhead,
  playMapDuration,
  playTimeToTaskTime,
  rulerTickLabels,
  timeToPercent,
} from "./timeline-helpers";

function entry(
  at: number,
  until: number | null,
  title: string,
): TimelineEntry {
  return {
    at,
    until,
    lane: "turn",
    title,
    target: { kind: "status" },
  };
}

test("timeToPercent maps the window onto 0..100", () => {
  expect(timeToPercent(1000, 1000, 2000)).toBe(0);
  expect(timeToPercent(1500, 1000, 2000)).toBe(50);
  expect(timeToPercent(2000, 1000, 2000)).toBe(100);
  expect(timeToPercent(500, 1000, 2000)).toBe(0);
  expect(timeToPercent(1000, 1000, 1000)).toBe(0);
});

test("barWidthPercent keeps points at least 4 px", () => {
  const trackWidthPx = 200;
  const point = barWidthPercent({
    at: 1500,
    until: null,
    from: 1000,
    to: 2000,
    trackWidthPx,
  });
  expect(point).toBe((MIN_BAR_PX / trackWidthPx) * 100);
  const long = barWidthPercent({
    at: 1000,
    until: 1500,
    from: 1000,
    to: 2000,
    trackWidthPx,
  });
  expect(long).toBe(50);
});

test("rulerTickLabels uses HH:mm and a date across midnight", () => {
  const from = new Date(2026, 11, 20, 10, 0, 0).getTime();
  const to = new Date(2026, 11, 20, 14, 0, 0).getTime();
  expect(rulerTickLabels(from, to)).toEqual([
    "10:00",
    "11:00",
    "12:00",
    "13:00",
    "14:00",
  ]);
  const nightFrom = new Date(2026, 11, 20, 23, 0, 0).getTime();
  const nightTo = new Date(2026, 11, 21, 1, 0, 0).getTime();
  const night = rulerTickLabels(nightFrom, nightTo);
  expect(night[0]).toBe("12-20 23:00");
  expect(night[4]).toBe("12-21 01:00");
});

test("buildPlayMap compresses gaps longer than two minutes", () => {
  const from = 0;
  const to = GAP_THRESHOLD_MS + 60_000;
  const map = buildPlayMap(from, to, [entry(0, 0, "start")]);
  expect(playMapDuration(map)).toBe(COMPRESSED_GAP_MS);
  const mid = playTimeToTaskTime(map, COMPRESSED_GAP_MS / 2);
  expect(mid).toBeGreaterThan(from);
  expect(mid).toBeLessThan(to);
});

test("buildPlayMap keeps short gaps at real duration", () => {
  const map = buildPlayMap(0, 60_000, [
    entry(0, 10_000, "a"),
    entry(20_000, 30_000, "b"),
  ]);
  expect(playMapDuration(map)).toBe(60_000);
});

test("entryIndexAtPlayhead picks the entry under or just before", () => {
  const entries = [
    entry(1000, 2000, "first"),
    entry(3000, null, "second"),
    entry(5000, 6000, "third"),
  ];
  expect(entryIndexAtPlayhead(entries, 500)).toBe(null);
  expect(entryIndexAtPlayhead(entries, 1000)).toBe(0);
  expect(entryIndexAtPlayhead(entries, 2500)).toBe(0);
  expect(entryIndexAtPlayhead(entries, 3000)).toBe(1);
  expect(entryIndexAtPlayhead(entries, 9000)).toBe(2);
});
