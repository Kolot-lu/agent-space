import { expect, test } from "nsh/test";
import { formatAttachmentClock, screenshotAttachmentName } from "./format-size";
import { fileNameFromPath, pathFromFileUrl } from "./file-url";

test("screenshotAttachmentName uses HH-MM-SS", () => {
  const name = screenshotAttachmentName(new Date(2026, 11, 19, 14, 8, 1));
  expect(name).toBe("Screenshot 14-08-01.png");
});

test("pathFromFileUrl decodes file URLs", () => {
  expect(pathFromFileUrl("file:///Users/me/shots/error.log")).toBe(
    "/Users/me/shots/error.log",
  );
  expect(fileNameFromPath("/Users/me/shots/error.log")).toBe("error.log");
  expect(formatAttachmentClock(Date.UTC(2026, 11, 19, 14, 8))).toMatch(
    /^\d{2}:\d{2}$/,
  );
});
