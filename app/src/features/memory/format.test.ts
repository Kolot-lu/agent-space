import { expect, test } from "nsh/test";
import { formatCount, formatPercent, formatRelativeTime } from "./format";

test("formatCount groups thousands", () => {
  expect(formatCount(3100)).toBe("3,100");
  expect(formatCount(18420)).toBe("18,420");
  expect(formatCount(0)).toBe("0");
});

test("formatRelativeTime matches the Memory last-indexed copy", () => {
  const now = Date.parse("2026-12-20T12:00:00Z");
  expect(formatRelativeTime(now - 20_000, now)).toBe("now");
  expect(formatRelativeTime(now - 4 * 60_000, now)).toBe("4 min ago");
});

test("formatPercent rounds download progress", () => {
  expect(formatPercent(312, 610)).toBe(51);
  expect(formatPercent(0, 0)).toBe(0);
});
