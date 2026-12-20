import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";

test("nav badge shows the pending item count", async () => {
  const app = await open("./change-history-harness-nav.tsx", {
    platform: "macos",
    width: 1100,
    height: 800,
  });
  await app.waitFor("id:project-settings-nav-history");
  await app.waitFor("id:project-settings-nav-history-badge");
  expect(
    appTexts(app).some((text) => text.includes("1")),
  ).toBe(true);
  expect(app.shows("id:project-settings-nav-history-badge")).toBe(true);
});

test("nav badge is hidden at zero", async () => {
  const app = await open("./change-history-harness-nav-empty.tsx", {
    platform: "macos",
    width: 1100,
    height: 800,
  });
  await app.waitFor("id:project-settings-nav-history");
  await app.wait(50);
  expect(app.shows("id:project-settings-nav-history-badge")).toBe(false);
});
