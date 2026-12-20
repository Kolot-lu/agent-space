import { expect, open, test } from "nsh/test";
import { appTexts } from "./question-test-texts";

test("send calls answerQuestion with the text and save_as rule", async () => {
  const app = await open("./question-answer-ok.tsx", {
    platform: "macos",
    width: 640,
    height: 400,
  });
  await app.waitFor("id:question-answer-box");
  await app.type("id:question-answer-input", "Prices include VAT.");
  await app.press("id:question-save-as-rule");
  await app.press("id:question-answer-send");
  await app.waitUntil(() =>
    appTexts(app).some((text) => text.includes("Prices include VAT.|rule")),
  );
  expect(
    appTexts(app).some((text) => text.includes("Prices include VAT.|rule")),
  ).toBe(true);
});

test("an answer error is shown inline", async () => {
  const app = await open("./question-answer-fail.tsx", {
    platform: "macos",
    width: 640,
    height: 400,
  });
  await app.waitFor("id:question-answer-box");
  await app.type("id:question-answer-input", "Use a mock.");
  await app.press("id:question-answer-send");
  await app.waitFor("id:question-answer-error");
  expect(appTexts(app).some((text) => text.includes("answer failed"))).toBe(true);
});
