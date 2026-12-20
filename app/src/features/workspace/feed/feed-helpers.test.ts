import { expect, test } from "nsh/test";
import type { AutonomyStopReason, FeedEntryDto } from "../../../generated";
import {
  autonomyLineText,
  interleaveByTime,
  mergeById,
  oldestFeedId,
  outcomeBadge,
  pageHasMore,
  previewChangedFiles,
  sortFeedByTime,
  stopReasonText,
  taskTitleOf,
  upsertById,
} from "./feed-helpers";

const PROJECT = "11111111-1111-4111-8111-111111111111";

function feed(
  id: string,
  at: number,
  text: string,
  kind: FeedEntryDto["kind"] = { kind: "status" },
): FeedEntryDto {
  return { id, project: PROJECT, at, kind, text };
}

test("mergeById and upsertById keep one copy per id", () => {
  const first = feed("a", 1, "one");
  const again = feed("a", 2, "two");
  const other = feed("b", 3, "three");
  expect(mergeById([first], [again, other]).map((row) => row.text)).toEqual([
    "two",
    "three",
  ]);
  expect(upsertById([first, other], again).map((row) => row.id)).toEqual([
    "b",
    "a",
  ]);
});

test("sortFeedByTime orders oldest first", () => {
  const rows = [feed("b", 20, "later"), feed("a", 10, "earlier")];
  expect(sortFeedByTime(rows).map((row) => row.id)).toEqual(["a", "b"]);
  expect(oldestFeedId(rows)).toBe("a");
});

test("interleaveByTime mixes activity and feed by at", () => {
  const mixed = interleaveByTime([
    {
      source: "feed",
      id: "feed-2",
      at: 30,
      entry: feed("feed-2", 30, "status"),
    },
    { source: "activity", id: "act-1", at: 10 },
    {
      source: "feed",
      id: "feed-1",
      at: 20,
      entry: feed("feed-1", 20, "report"),
    },
    { source: "activity", id: "act-2", at: 20 },
  ]);
  expect(mixed.map((row) => row.id)).toEqual([
    "act-1",
    "act-2",
    "feed-1",
    "feed-2",
  ]);
});

test("outcomeBadge maps completed to Done and keeps the rest", () => {
  expect(outcomeBadge("completed")).toEqual({ kind: "done", label: "Done" });
  expect(outcomeBadge("blocked")).toEqual({ kind: "waiting", label: "Blocked" });
  expect(outcomeBadge("failed")).toEqual({ kind: "failed", label: "Failed" });
  expect(outcomeBadge("crashed")).toEqual({ kind: "failed", label: "Crashed" });
});

test("stopReasonText covers every AutonomyStopReason", () => {
  const cases: Array<[AutonomyStopReason, string]> = [
    [
      { kind: "budget_tokens", used: 1200, limit: 5000 },
      "used 1.2k of 5k tokens",
    ],
    [{ kind: "budget_time", minutes: 45 }, "used 45 minutes"],
    [
      {
        kind: "repeated_failures",
        task: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        count: 3,
      },
      "task failed 3 times",
    ],
    [
      {
        kind: "unanswerable_permission",
        request: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
      },
      "permission",
    ],
    [
      {
        kind: "phase_finished",
        phase: "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
      },
      "phase finished",
    ],
    [{ kind: "plan_finished" }, "plan finished"],
    [{ kind: "user_paused" }, "paused by you"],
  ];
  for (const [reason, text] of cases) {
    expect(stopReasonText(reason)).toBe(text);
  }
});

test("taskTitleOf falls back to task and file preview caps at three", () => {
  expect(taskTitleOf(null, "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa")).toBe("task");
  expect(
    previewChangedFiles(["a.rs", "b.rs", "c.rs", "d.rs", "e.rs"]),
  ).toEqual({ shown: ["a.rs", "b.rs", "c.rs"], more: 2 });
  expect(pageHasMore(50)).toBe(true);
  expect(pageHasMore(12)).toBe(false);
});

test("autonomyLineText prefers the stored feed text", () => {
  expect(
    autonomyLineText(feed("x", 1, "Autonomy stopped: paused by you", { kind: "autonomy" })),
  ).toBe("Autonomy stopped: paused by you");
  expect(autonomyLineText(feed("y", 1, "  ", { kind: "autonomy" }))).toBe(
    "Autonomy stopped",
  );
});
