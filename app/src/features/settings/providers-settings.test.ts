import { expect, test } from "nsh/test";
import { updateNoticeText } from "./providers-settings";

test("the note after Update names the provider and the version", () => {
  expect(updateNoticeText("Claude Code", { kind: "latest", version: "2.1.352" })).toBe(
    "Claude Code 2.1.352 is the latest version",
  );
  expect(updateNoticeText("Claude Code", { kind: "updated", version: "2.2.0" })).toBe(
    "Claude Code updated to 2.2.0",
  );
  expect(updateNoticeText("Cursor", { kind: "latest", version: undefined })).toBe(
    "Cursor is the latest version",
  );
  expect(updateNoticeText("Cursor", undefined)).toBe("");
});
