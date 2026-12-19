import { expect, test } from "nsh/test";
import {
  classLabel,
  exitPill,
  finishedNote,
  formatArgv,
  formatDurationMs,
  formatElapsed,
  formatProgress,
  formatProgressShort,
  formatQueueReason,
  formatRssBytes,
  killerLabel,
  progressPercent,
  shortArgv,
  shortId,
} from "./format";

test("formatQueueReason covers cap, RAM and CPU", () => {
  expect(
    formatQueueReason({ type: "heavy_cap", running: 2, cap: 2 }),
  ).toBe("2 of 2 heavy running");
  expect(formatQueueReason({ type: "memory", used_percent: 82 })).toBe("RAM 82 %");
  expect(formatQueueReason({ type: "load", load_percent: 95 })).toBe("CPU 95 %");
  expect(formatQueueReason({ type: "disk", free_percent: 4 })).toBe("Disk 4 %");
});

test("formatProgress for tests and builds", () => {
  expect(
    formatProgress({
      type: "tests",
      passed: 126,
      failed: 2,
      skipped: 0,
      total: 240,
    }),
  ).toBe("128/240 ✓ 126 ✗ 2");
  expect(formatProgress({ type: "build", done: 212, total: 318 })).toBe(
    "Compiling 212/318 crates",
  );
  expect(progressPercent({ type: "tests", passed: 50, failed: 0, skipped: 0, total: 100 })).toBe(
    50,
  );
});

test("duration and exit pills", () => {
  expect(formatDurationMs(62_000)).toBe("1m 02s");
  expect(formatElapsed(1_000, 4_000)).toBe("3s");
  expect(exitPill({ type: "exited", code: 0 })?.label).toBe("Success · 0");
  expect(exitPill({ type: "exited", code: 101 })?.label).toBe("Failed · 101");
  expect(exitPill({ type: "killed", by: { type: "user" }, reason: "x" })?.kind).toBe(
    "killed",
  );
});

test("finished notes and helpers", () => {
  expect(
    finishedNote(
      { type: "killed", by: { type: "guard" }, reason: "policy" },
      () => "backend",
    ),
  ).toBe("Killed by memory guard: policy");
  expect(killerLabel({ type: "user" }, () => "")).toBe("you");
  expect(killerLabel({ type: "guard" }, () => "")).toBe("memory guard");
  expect(formatArgv(["cargo", "test", "-p", "orders"])).toBe("cargo test -p orders");
  expect(shortArgv(["cargo", "test", "-p", "orders"])).toBe("cargo test");
  expect(shortArgv(["pnpm"])).toBe("pnpm");
  expect(
    formatProgressShort({
      type: "tests",
      passed: 12,
      failed: 0,
      skipped: 0,
      total: 40,
    }),
  ).toBe("12/40");
  expect(classLabel("e2e")).toBe("E2E");
  expect(formatRssBytes(3_300_000_000)).toBe("3.1 GB");
  expect(shortId("abcdefghij")).toBe("abcdefgh");
});
