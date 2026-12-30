import { expect, test } from "nsh/test";
import type { QuestionDto } from "../../generated";
import { WAITING_REPLY_CONTEXT, replyIsWaiting, waitingReplyTexts } from "./waiting-reply";

function question(text: string, context: string | null): QuestionDto {
  return { text, context } as QuestionDto;
}

test("only questions KAS made from a reply are waiting texts", () => {
  const texts = waitingReplyTexts([
    question("May I delete it?", WAITING_REPLY_CONTEXT),
    question("Which store?", null),
    question("…long tail?", WAITING_REPLY_CONTEXT),
  ]);
  expect(texts).toEqual(["May I delete it?", "long tail?"]);
});

test("a reply is marked when its last paragraph is the waiting question", () => {
  const waiting = ["May I delete it?"];
  expect(replyIsWaiting("Output is 42 GB.\n\nMay I delete it?", waiting)).toBe(true);
  expect(replyIsWaiting("May I delete it?\n\nDone.", waiting)).toBe(false);
  expect(replyIsWaiting("Anything", [])).toBe(false);
});
