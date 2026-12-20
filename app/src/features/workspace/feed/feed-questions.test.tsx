import { expect, open, test } from "nsh/test";
import { appTexts } from "../../questions/question-test-texts";

async function openQuestions() {
  const app = await open("./feed-harness-questions.tsx", {
    platform: "macos",
    width: 1100,
    height: 1000,
  });
  await app.waitUntil(() =>
    appTexts(app).some(
      (text) =>
        text.includes("Question escalated to you") ||
        text.includes("asks · escalated"),
    ),
  );
  return app;
}

test("an escalated question appears at the top of the feed", async () => {
  const app = await openQuestions();
  const joined = appTexts(app).join("\n");
  expect(joined.includes("Should checkout show prices including VAT")).toBe(
    true,
  );
  expect(joined.includes("Waiting on you")).toBe(true);
  expect(joined.includes("1 question")).toBe(true);
  expect(joined.indexOf("Should checkout show prices including VAT")).toBeLessThan(
    joined.indexOf("Please add catalog search."),
  );
});

test("question_changed reload hides the card once the question is answered", async () => {
  const app = await openQuestions();
  await app.press("id:feed-harness-resolve-question");
  await app.waitUntil(
    () =>
      !appTexts(app).some((text) =>
        text.includes("asks · escalated by coordinator"),
      ),
  );
  expect(
    appTexts(app).some((text) =>
      text.includes(
        "Should checkout show prices including VAT, or VAT as a separate line?",
      ),
    ),
  ).toBe(false);
});
