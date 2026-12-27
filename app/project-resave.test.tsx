import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("saving the project keeps the feed and the agents instead of reading them again", async () => {
  const app = await openHarness("./tests/test-project-resave.tsx");
  const reads = () => screenTexts(app).find((t) => t.startsWith("reads "));
  await app.waitFor("id:feed-empty");
  await new Promise((resolve) => setTimeout(resolve, 300));
  const before = reads();
  await app.press("id:harness-resave");
  await app.press("id:harness-resave");
  await new Promise((resolve) => setTimeout(resolve, 300));
  expect(screenTexts(app).some((t) => t.includes("!!"))).toBe(true);
  expect(reads()).toBe(before);
});
