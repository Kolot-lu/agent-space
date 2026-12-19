import { expect, test } from "nsh/test";
import { backupReasonLabel, formatBackupWhen } from "./format";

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
