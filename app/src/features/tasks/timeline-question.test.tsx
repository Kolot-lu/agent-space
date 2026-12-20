import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import {
  MEMORY_QUESTION_ID,
  WAITING_QUESTION_ID,
} from "./timeline-question-fixtures";

test("timeline message with a question id shows the question bubble", async () => {
  const app = await open("./timeline-question-shot.tsx", {
    platform: "macos",
    width: 900,
    height: 800,
  });
  await app.waitFor("id:timeline-bar-0");
  await app.press("id:timeline-bar-0");
  await app.waitFor(`id:question-state-${MEMORY_QUESTION_ID}`);
  expect(
    appTexts(app).some((text) => text.includes("Answered from memory")),
  ).toBe(true);
  await app.press("id:timeline-bar-1");
  await app.waitFor(`id:question-state-${WAITING_QUESTION_ID}`);
  expect(appTexts(app).some((text) => text.includes("Waiting on you"))).toBe(
    true,
  );
});
