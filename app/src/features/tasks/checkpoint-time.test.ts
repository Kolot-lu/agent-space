import { expect, test } from "nsh/test";
import {
  checkpointDetailLine,
  formatCheckpointTime,
} from "./checkpoint-time";

test("formatCheckpointTime shows HH:MM for today", () => {
  const noon = new Date(2024, 5, 15, 12, 0, 0).getTime();
  const created = Math.floor(new Date(2024, 5, 15, 10, 2, 0).getTime() / 1000);
  expect(formatCheckpointTime(created, noon)).toBe("10:02");
});

test("formatCheckpointTime adds date when not today", () => {
  const noon = new Date(2024, 5, 16, 12, 0, 0).getTime();
  const created = Math.floor(new Date(2024, 5, 15, 10, 2, 0).getTime() / 1000);
  expect(formatCheckpointTime(created, noon)).toBe("10:02 · 2024-06-15");
});

test("checkpointDetailLine formats stats", () => {
  expect(
    checkpointDetailLine({ files: 3, added: 142, removed: 0 }),
  ).toBe("3 files · +142 −0");
});

test("checkpointDetailLine singularizes one file", () => {
  expect(
    checkpointDetailLine({ files: 1, added: 0, removed: 0 }),
  ).toBe("1 file · +0 −0");
});

test("checkpointDetailLine shows No changes when files is 0", () => {
  expect(
    checkpointDetailLine({ files: 0, added: 0, removed: 0 }),
  ).toBe("No changes");
});
