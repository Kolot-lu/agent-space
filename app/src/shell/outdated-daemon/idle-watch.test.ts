import { expect, test } from "nsh/test";
import { manualScheduler } from "./fake-scheduler";
import { createIdleWatch } from "./idle-watch";

function watchWithCalls() {
  const calls: number[] = [];
  const scheduler = manualScheduler();
  const watch = createIdleWatch({
    debounceMs: 2_000,
    onIdle: () => {
      calls.push(1);
    },
    schedule: scheduler.schedule,
  });
  return { calls, scheduler, watch };
}

test("all agents idle after debounce calls onIdle once", () => {
  const { calls, scheduler, watch } = watchWithCalls();
  watch.noteAnyBusy(false);
  expect(scheduler.isPending()).toBe(true);
  scheduler.fire();
  expect(calls).toEqual([1]);
  watch.noteAnyBusy(false);
  expect(scheduler.isPending()).toBe(true);
  scheduler.fire();
  expect(calls).toEqual([1, 1]);
  watch.dispose();
});

test("an agent going busy within the debounce cancels the restart", () => {
  const { calls, scheduler, watch } = watchWithCalls();
  watch.noteAnyBusy(false);
  expect(scheduler.isPending()).toBe(true);
  watch.noteAnyBusy(true);
  expect(scheduler.clearCount()).toBe(1);
  expect(scheduler.isPending()).toBe(false);
  expect(calls).toEqual([]);
  watch.dispose();
});
