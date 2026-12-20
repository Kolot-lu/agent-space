import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";

test("onboardProject shows findings counts then opens review", async () => {
  const app = await open("./changeset-harness-onboard.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:onboarding-root");
  await app.waitUntil(() =>
    appTexts(app).some((text) => text.includes("1 repo found")),
  );
  expect(appTexts(app).some((text) => text.includes("2 rule files"))).toBe(
    true,
  );
  expect(
    appTexts(app).some((text) => text.includes("1 .env file (2 keys)")),
  ).toBe(true);
  await app.waitFor("id:changeset-review-root");
  expect(app.shows("id:changeset-review-root")).toBe(true);
});

test("an onboarding error is shown inline", async () => {
  const app = await open("./changeset-harness-onboard-fail.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:onboarding-error");
  expect(appTexts(app).some((text) => text.includes("scan failed"))).toBe(true);
  expect(app.shows("id:changeset-review-root")).toBe(false);
});
