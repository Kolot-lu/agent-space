import { expect, test } from "nsh/test";
import { copyableMessageText } from "./activity-copy";
import type { TranscriptItem } from "./transcript";

test("copyableMessageText uses raw Markdown for assistant replies", () => {
  const item: TranscriptItem = {
    type: "message",
    id: "1",
    text: "## Hello\n\n**bold**",
    streaming: false,
  };
  expect(copyableMessageText(item)).toBe("## Hello\n\n**bold**");
});

test("copyableMessageText uses bubble text for user messages", () => {
  const item: TranscriptItem = {
    type: "user",
    id: "2",
    text: "Please fix VAT",
    attachments: [],
    at: 2,
  };
  expect(copyableMessageText(item)).toBe("Please fix VAT");
});

test("copyableMessageText uses tool output alone", () => {
  const withOutput: TranscriptItem = {
    type: "tool",
    id: "3",
    callId: "c1",
    title: "ls",
    toolKind: "execute",
    status: "completed",
    output: "a\nb",
  };
  expect(copyableMessageText(withOutput)).toBe("a\nb");
  const noOutput: TranscriptItem = {
    type: "tool",
    id: "4",
    callId: "c2",
    title: "rm",
    toolKind: "execute",
    status: "pending",
  };
  expect(copyableMessageText(noOutput)).toBe("");
});
