import { expect, test } from "nsh/test";
import { createSidecarRespawn, type RespawnClock } from "./sidecar-respawn";

/** A clock whose timers fire only when the test advances it. */
function manualClock() {
  let now = 0;
  let timers: { at: number; run: () => void }[] = [];
  const clock: RespawnClock = {
    now: () => now,
    after: (ms, run) => {
      const timer = { at: now + ms, run };
      timers.push(timer);
      return () => {
        timers = timers.filter((t) => t !== timer);
      };
    },
  };
  const advance = async (ms: number): Promise<void> => {
    now += ms;
    const due = timers.filter((t) => t.at <= now);
    timers = timers.filter((t) => t.at > now);
    due.forEach((t) => t.run());
    await new Promise<void>((resolve) => setTimeout(resolve, 0));
  };
  return { clock, advance, pending: () => timers.map((t) => t.at - now) };
}

const settle = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

test("a sidecar lost after a healthy spell is restarted at once", async () => {
  const { clock, advance } = manualClock();
  let attempts = 0;
  const respawn = createSidecarRespawn({
    clock,
    attempt: async () => {
      attempts += 1;
      return true;
    },
  });
  respawn.trigger();
  await advance(0);
  expect(attempts).toBe(1);
  await advance(60_000);
  respawn.trigger();
  await advance(0);
  expect(attempts).toBe(2);
  respawn.stop();
});

test("a sidecar that keeps exiting is retried with a growing wait capped at 30 s", async () => {
  const { clock, advance, pending } = manualClock();
  let attempts = 0;
  const respawn = createSidecarRespawn({
    clock,
    attempt: async () => {
      attempts += 1;
      return false;
    },
  });
  respawn.trigger();
  await advance(0);
  expect(attempts).toBe(1);
  const waits: number[] = [];
  for (let i = 0; i < 7; i += 1) {
    waits.push(pending()[0]!);
    await advance(pending()[0]!);
  }
  expect(waits).toEqual([1_000, 2_000, 4_000, 8_000, 16_000, 30_000, 30_000]);
  respawn.stop();
});

test("a restart that exits again right away waits, a spell of 60 s resets the wait", async () => {
  const { clock, advance, pending } = manualClock();
  let attempts = 0;
  const respawn = createSidecarRespawn({
    clock,
    attempt: async () => {
      attempts += 1;
      return true;
    },
  });
  respawn.trigger();
  await advance(0);
  await advance(5_000);
  respawn.trigger();
  expect(pending()).toEqual([1_000]);
  await advance(1_000);
  expect(attempts).toBe(2);
  await advance(60_000);
  respawn.trigger();
  expect(pending()).toEqual([0]);
  respawn.stop();
});

test("no attempt runs after stop", async () => {
  const { clock, advance, pending } = manualClock();
  let attempts = 0;
  const respawn = createSidecarRespawn({
    clock,
    attempt: async () => {
      attempts += 1;
      return false;
    },
  });
  respawn.trigger();
  await advance(0);
  expect(pending().length).toBe(1);
  respawn.stop();
  expect(pending().length).toBe(0);
  await advance(60_000);
  respawn.trigger();
  await settle();
  expect(attempts).toBe(1);
});
