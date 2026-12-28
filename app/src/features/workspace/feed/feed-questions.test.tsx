import { expect, open, test } from "nsh/test";
import { appTexts } from "../../questions/question-test-texts";
import { QUESTION_ESCALATED } from "./feed-question-fixtures";

async function openQuestions() {
  const app = await open("./feed-harness-questions.tsx", {
    platform: "macos",
    width: 1100,
    height: 1000,
  });
  await app.waitFor(`id:needs-you-question-${QUESTION_ESCALATED}`);
  return app;
}

const TEXT = "Should checkout show prices including VAT, or VAT as a separate line?";

test("an escalated question is listed in Needs you, once", async () => {
  const app = await openQuestions();
  const texts = appTexts(app);
  expect(texts.filter((text) => text.includes(TEXT))).toEqual([TEXT]);
  expect(texts).toContain("frontend asks");
  expect(texts).toContain("NEEDS YOU · 1");
});

test("question_changed reload drops the row once the question is answered", async () => {
  const app = await openQuestions();
  await app.press("id:feed-harness-resolve-question");
  await app.waitFor(`id:needs-you-question-${QUESTION_ESCALATED}`, { state: "gone" });
  expect(appTexts(app)).toContain("NEEDS YOU · 0");
});

test("Answer on the card opens the dialog with the whole question", async () => {
  const app = await openQuestions();
  await app.press(`id:needs-you-answer-${QUESTION_ESCALATED}`);
  await app.waitFor("id:question-dialog");
  expect(app.shows("id:question-answer-input-0")).toBe(true);
});
