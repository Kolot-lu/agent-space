import { expect, test } from "nsh/test";
import {
  autoHoursLeft,
  classBadgeLabel,
  cleanupToastText,
  diskFreeOfTotal,
  formatRelativeTime,
  isAbsoluteStoragePath,
  needsTypedConfirm,
  nestedStoragePath,
  storageItemName,
} from "./format";
import { sampleStorageItem } from "./sample";

const NOW = Date.parse("2026-12-20T12:00:00Z");

test("relative time and auto-remove hours", () => {
  expect(formatRelativeTime(NOW - 10_000, NOW)).toBe("now");
  expect(formatRelativeTime(NOW - 5 * 60_000, NOW)).toBe("5 min ago");
  expect(formatRelativeTime(NOW - 19 * 3_600_000, NOW)).toBe("19 h ago");
  expect(autoHoursLeft(NOW - 19 * 3_600_000, NOW)).toBe("5 h");
  expect(classBadgeLabel({ type: "auto", since: NOW - 19 * 3_600_000 }, NOW)).toBe(
    "Auto-remove in 5 h",
  );
});

test("typed confirm applies to dirty and unmerged worktrees", () => {
  expect(
    needsTypedConfirm(
      sampleStorageItem({ class: { type: "keep", reason: "unmerged" } }),
    ),
  ).toBe(true);
  expect(
    needsTypedConfirm(
      sampleStorageItem({ class: { type: "keep", reason: "in_use" } }),
    ),
  ).toBe(false);
  expect(storageItemName("worktrees/tests/catalog-fixtures")).toBe(
    "catalog-fixtures",
  );
  expect(
    nestedStoragePath(
      "worktrees/tests/catalog-fixtures/target",
      "worktrees/tests/catalog-fixtures",
    ),
  ).toBe("target/");
});

test("disk free of total keeps probe gigabytes", () => {
  const gb = 1024 * 1024 * 1024;
  expect(diskFreeOfTotal(48 * gb, 460 * gb)).toBe("48 GB free of 460 GB");
});

test("absolute path check and cleanup toast", () => {
  expect(isAbsoluteStoragePath("/tmp/kas/shop-api")).toBe(true);
  expect(isAbsoluteStoragePath("kas-storage/shop-api")).toBe(false);
  expect(
    cleanupToastText({
      removed: ["a"],
      freed_bytes: 9.1 * 1024 * 1024 * 1024,
      kept: [
        { id: "k1", reason: "in_use" },
        { id: "k2", reason: "in_use" },
      ],
      needs_approval: [],
    }),
  ).toBe("Freed 9.1 GB · 2 items kept (in use)");
});
