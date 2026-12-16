import { expect, test } from "nsh/test";
import { createIdleWatch } from "./idle-watch";

test("all agents idle after debounce calls onIdle once", () => {
  const calls: number[] = [];
  let scheduled: (() => void) | null = null;
  const watch = createIdleWatch({
    debounceMs: 2_000,
    onIdle: () => {
      calls.push(1);
    },
    schedule: (run) => {
      scheduled = run;
      return {
        clear: () => {
          scheduled = null;
        },
      };
    },
  });
  watch.noteAnyBusy(false);
  expect(scheduled).not.toBe(null);
  scheduled!();
  expect(calls).toEqual([1]);
  watch.noteAnyBusy(false);
  expect(scheduled).not.toBe(null);
  scheduled!();
  expect(calls).toEqual([1, 1]);
  watch.dispose();
});

test("an agent going busy within the debounce cancels the restart", () => {
  const calls: number[] = [];
  let scheduled: (() => void) | null = null;
  let cleared = 0;
  const watch = createIdleWatch({
    debounceMs: 2_000,
    onIdle: () => {
      calls.push(1);
    },
    schedule: (run) => {
      scheduled = run;
      return {
        clear: () => {
          cleared += 1;
          scheduled = null;
        },
      };
    },
  });
  watch.noteAnyBusy(false);
  expect(scheduled).not.toBe(null);
  watch.noteAnyBusy(true);
  expect(cleared).toBe(1);
  expect(scheduled).toBe(null);
  expect(calls).toEqual([]);
  watch.dispose();
});
