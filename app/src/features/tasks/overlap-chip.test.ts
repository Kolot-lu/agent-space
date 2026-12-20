import { expect, test } from "nsh/test";
import type { Overlap, Task } from "../../generated";
import {
  overlapChipCopy,
  showsOverlapChip,
  taskTitles,
} from "./overlap-chip";

const PROJECT = "11111111-1111-4111-8111-111111111111";
const A = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1";
const B = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb2";
const C = "cccccccc-cccc-4ccc-8ccc-ccccccccccc3";
const D = "dddddddd-dddd-4ddd-8ddd-ddddddddddd4";

function task(id: string, title: string): Task {
  return {
    id,
    project_id: PROJECT,
    title,
    spec: { description: "", steps: [], files: [], acceptance: [] },
    role: "backend",
    status: { type: "in_progress" },
    depends_on: [],
    active_ms: 0,
  };
}

function pair(taskA: string, taskB: string, paths: string[]): Overlap {
  return { task_a: taskA, task_b: taskB, paths };
}

test("one partner uses the other task title", () => {
  const copy = overlapChipCopy(
    A,
    [pair(A, B, ["crates/orders/**"])],
    taskTitles([task(A, "Orders API"), task(B, "Checkout UI")]),
  );
  expect(copy?.text).toBe(
    "touches crates/orders/** also edited by “Checkout UI”",
  );
  expect(copy?.accessibilityLabel).toBe(copy?.text);
});

test("several partners name the first title and the rest", () => {
  const copy = overlapChipCopy(
    A,
    [
      pair(A, B, ["crates/orders/**"]),
      pair(A, C, ["crates/orders/**"]),
      pair(A, D, ["crates/pay/**"]),
    ],
    taskTitles([
      task(A, "Orders API"),
      task(B, "Alpha"),
      task(C, "Beta"),
      task(D, "Gamma"),
    ]),
  );
  expect(copy?.text).toBe(
    "touches crates/orders/** (+1) also edited by “Alpha” and 2 more",
  );
});

test("several shared paths show the first path plus the extra count", () => {
  const copy = overlapChipCopy(
    B,
    [
      pair(A, B, [
        "crates/orders/src/lib.rs",
        "crates/orders/**",
        "crates/pay/**",
      ]),
    ],
    taskTitles([task(A, "Orders API"), task(B, "Checkout UI")]),
  );
  expect(copy?.text).toBe(
    "touches crates/orders/** (+2) also edited by “Orders API”",
  );
  expect(copy?.accessibilityLabel).toBe(
    "touches crates/orders/**, crates/orders/src/lib.rs, crates/pay/** also edited by “Orders API”",
  );
});

test("a missing partner falls back to the short id", () => {
  const copy = overlapChipCopy(
    A,
    [pair(A, B, ["crates/orders/**"])],
    taskTitles([task(A, "Orders API")]),
  );
  expect(copy?.text).toBe(
    "touches crates/orders/** also edited by “bbbbbbbb”",
  );
});

test("showsOverlapChip is only In progress and Review", () => {
  expect(showsOverlapChip({ type: "in_progress" })).toBe(true);
  expect(showsOverlapChip({ type: "review" })).toBe(true);
  expect(showsOverlapChip({ type: "todo" })).toBe(false);
  expect(showsOverlapChip({ type: "done" })).toBe(false);
  expect(
    showsOverlapChip({ type: "blocked", resume_to: "in_progress" }),
  ).toBe(false);
});
