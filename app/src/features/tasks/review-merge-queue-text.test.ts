import { expect, test } from "nsh/test";
import type { MergeEntryDto } from "../../generated";
import {
  canCancelMerge,
  canRetryMerge,
  mergeQueueLine,
} from "./review-merge-queue-text";

const BASE: MergeEntryDto = {
  id: "e2",
  project: "p1",
  task: "t1",
  repo: "r1",
  repo_name: "app",
  branch: "kas/p/w",
  target: "main",
  step: { type: "queued" },
  attempts: 0,
  queued_at: 2,
  updated_at: 2,
};

test("queued line includes position and repo when the task spans repos", () => {
  const first: MergeEntryDto = { ...BASE, id: "e1", queued_at: 1 };
  expect(mergeQueueLine(BASE, [first, BASE])).toBe("Queued for merge (#2)");
  const other: MergeEntryDto = { ...BASE, id: "e3", repo: "r2", repo_name: "api" };
  expect(mergeQueueLine(BASE, [first, BASE, other])).toBe(
    "Queued for merge (#2 in app)",
  );
});

test("live steps and failure reasons", () => {
  expect(mergeQueueLine({ ...BASE, step: { type: "updating" } }, [BASE])).toBe(
    "Updating",
  );
  expect(
    mergeQueueLine(
      { ...BASE, step: { type: "checking", done: 2, total: 3 } },
      [BASE],
    ),
  ).toBe("Running checks 2/3");
  expect(mergeQueueLine({ ...BASE, step: { type: "advancing" } }, [BASE])).toBe(
    "Merging",
  );
  expect(
    mergeQueueLine(
      {
        ...BASE,
        step: {
          type: "sent_back",
          reason: { type: "check_failed", check: "fmt", run: "c1" },
        },
      },
      [BASE],
    ),
  ).toBe("Sent back: check fmt failed");
  expect(
    mergeQueueLine(
      {
        ...BASE,
        step: { type: "blocked", reason: { type: "target_moving" } },
      },
      [BASE],
    ),
  ).toBe("Blocked: target kept moving");
});

test("multi-repo lines name the repo", () => {
  const other: MergeEntryDto = {
    ...BASE,
    id: "e3",
    repo: "r2",
    repo_name: "api",
    step: { type: "blocked", reason: { type: "target_moving" } },
  };
  expect(
    mergeQueueLine(
      { ...BASE, step: { type: "checking", done: 2, total: 3 } },
      [BASE, other],
    ),
  ).toBe("Running checks 2/3 in app");
  expect(mergeQueueLine(other, [BASE, other])).toBe(
    "Blocked in api: target kept moving",
  );
});

test("retry is blocked-only and cancel skips finished steps", () => {
  expect(canRetryMerge({ type: "blocked", reason: { type: "target_moving" } })).toBe(
    true,
  );
  expect(canRetryMerge({ type: "queued" })).toBe(false);
  expect(canCancelMerge({ type: "queued" })).toBe(true);
  expect(canCancelMerge({ type: "blocked", reason: { type: "target_moving" } })).toBe(
    true,
  );
  expect(
    canCancelMerge({
      type: "sent_back",
      reason: { type: "check_failed", check: "fmt", run: "c1" },
    }),
  ).toBe(false);
});
