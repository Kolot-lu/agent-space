import { expect, test } from "nsh/test";
import {
  backupReasonLabel,
  formatBackupWhen,
  formatByteSize,
} from "./format";

test("formatByteSize rounds to B / KB / MB", () => {
  expect(formatByteSize(500)).toBe("500 B");
  expect(formatByteSize(2048)).toBe("2 KB");
  expect(formatByteSize(48 * 1024 * 1024)).toBe("48 MB");
  expect(formatByteSize(4.5 * 1024 * 1024)).toBe("4.5 MB");
});

test("formatBackupWhen uses Today or month day", () => {
  const now = Date.parse("2026-12-18T15:00:00");
  const todayUnix = Math.floor(Date.parse("2026-12-18T09:05:00") / 1000);
  const earlierUnix = Math.floor(Date.parse("2026-12-17T09:00:00") / 1000);
  expect(formatBackupWhen(todayUnix, now)).toBe("Today 09:05");
  expect(formatBackupWhen(earlierUnix, now)).toMatch(/^Dec 17 /);
});

test("backupReasonLabel covers every reason", () => {
  expect(backupReasonLabel("daily")).toBe("Daily");
  expect(backupReasonLabel("manual")).toBe("Manual");
  expect(backupReasonLabel("before_migration")).toBe("Before migration");
  expect(backupReasonLabel("before_restore")).toBe("Before restore");
  expect(backupReasonLabel("before_update")).toBe("Before update");
});
