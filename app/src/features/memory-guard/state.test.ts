import { expect, test } from "nsh/test";
import type { CommandRun } from "../../generated";
import {
  bannerRearmAt,
  deriveGuardView,
  isSnoozeActive,
  nextBannerDismissed,
  shouldAutoOpenAsk,
  shouldShowBanner,
} from "./state";
import { GUARD_LIMITS, guardHeavy, guardLoad } from "./test-fixtures";

test("unknown load is ok; 84 stays ok; 85 is warn; 95 is act", () => {
  expect(deriveGuardView(null, GUARD_LIMITS, []).level).toBe("ok");
  expect(deriveGuardView(guardLoad(84), GUARD_LIMITS, []).level).toBe("ok");
  expect(deriveGuardView(guardLoad(85), GUARD_LIMITS, []).level).toBe("warn");
  expect(deriveGuardView(guardLoad(94), GUARD_LIMITS, []).level).toBe("warn");
  expect(deriveGuardView(guardLoad(95), GUARD_LIMITS, []).level).toBe("act");
  expect(deriveGuardView(guardLoad(85), GUARD_LIMITS, []).warnAt).toBe(85);
  expect(deriveGuardView(guardLoad(95), GUARD_LIMITS, []).actAt).toBe(95);
});

test("banner dismiss stays until re-arm at warn − 5", () => {
  expect(shouldShowBanner({ level: "warn", dismissed: false })).toBe(true);
  expect(shouldShowBanner({ level: "warn", dismissed: true })).toBe(false);
  expect(bannerRearmAt(85)).toBe(80);
  expect(
    nextBannerDismissed({ ram: 81, warnAt: 85, dismissed: true }),
  ).toBe(true);
  expect(
    nextBannerDismissed({ ram: 80, warnAt: 85, dismissed: true }),
  ).toBe(false);
  expect(
    shouldShowBanner({
      level: "warn",
      dismissed: nextBannerDismissed({ ram: 80, warnAt: 85, dismissed: true }),
    }),
  ).toBe(true);
});

test("ask auto-opens only for Ask at act with killable heavy and armed", () => {
  expect(
    shouldAutoOpenAsk({
      level: "act",
      policy: "ask",
      killableHeavyCount: 1,
      snoozed: false,
      askArmed: true,
    }),
  ).toBe(true);
  expect(
    shouldAutoOpenAsk({
      level: "act",
      policy: "warn",
      killableHeavyCount: 1,
      snoozed: false,
      askArmed: true,
    }),
  ).toBe(false);
  expect(
    shouldAutoOpenAsk({
      level: "act",
      policy: "auto",
      killableHeavyCount: 1,
      snoozed: false,
      askArmed: true,
    }),
  ).toBe(false);
  expect(
    shouldAutoOpenAsk({
      level: "act",
      policy: "ask",
      killableHeavyCount: 0,
      snoozed: false,
      askArmed: true,
    }),
  ).toBe(false);
  expect(
    shouldAutoOpenAsk({
      level: "act",
      policy: "ask",
      killableHeavyCount: 1,
      snoozed: true,
      askArmed: true,
    }),
  ).toBe(false);
  expect(
    shouldAutoOpenAsk({
      level: "warn",
      policy: "ask",
      killableHeavyCount: 1,
      snoozed: false,
      askArmed: true,
    }),
  ).toBe(false);
});

test("snooze clears below act or after deadline", () => {
  expect(
    isSnoozeActive({
      snoozeUntil: 1_000,
      ram: 96,
      actAt: 95,
      now: 500,
    }),
  ).toBe(true);
  expect(
    isSnoozeActive({
      snoozeUntil: 1_000,
      ram: 94,
      actAt: 95,
      now: 500,
    }),
  ).toBe(false);
  expect(
    isSnoozeActive({
      snoozeUntil: 1_000,
      ram: 96,
      actAt: 95,
      now: 1_000,
    }),
  ).toBe(false);
});

test("heavyRunning counts running heavy classes", () => {
  const light: CommandRun = { ...guardHeavy("c", 3), class: "server" };
  const view = deriveGuardView(guardLoad(87), GUARD_LIMITS, [
    guardHeavy("a", 1),
    guardHeavy("b", 2),
    light,
  ]);
  expect(view.heavyRunning).toBe(2);
});
