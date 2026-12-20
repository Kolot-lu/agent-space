import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";

test("agent with a blocking escalated question shows Waiting on you", async () => {
  const app = await open("./agent-question-shot.tsx", {
    platform: "macos",
    width: 900,
    height: 800,
  });
  await app.waitFor("id:agent-open-question");
  await app.waitFor("id:workspace-detail-status");
  const joined = appTexts(app).join("\n");
  expect(joined.includes("Waiting on you")).toBe(true);
  expect(joined.includes("Question to coordinator")).toBe(true);
  expect(
    joined.includes("Should checkout show prices including VAT"),
  ).toBe(true);
});
