import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";

test("two pending items show 2 changes need approval", async () => {
  const app = await open("./changeset-harness-badge.tsx", {
    platform: "macos",
    width: 640,
    height: 200,
  });
  await app.waitFor("id:top-bar-pending-changes");
  expect(
    appTexts(app).some((text) => text.includes("2 changes need approval")),
  ).toBe(true);
});

test("zero pending items hides the badge", async () => {
  const app = await open("./changeset-harness-badge-empty.tsx", {
    platform: "macos",
    width: 640,
    height: 200,
  });
  await app.wait(50);
  expect(app.shows("id:top-bar-pending-changes")).toBe(false);
});
