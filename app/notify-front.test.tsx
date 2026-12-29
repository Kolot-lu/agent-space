import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const NOTE = "Not allowed in system settings";

test("the permission is read again when the window comes back, and the notice shows", async () => {
  const app = await openHarness("./tests/test-notify-front.tsx", { width: 1000, height: 900 });
  await app.waitFor("id:notify-permission-note");
  await app.press("id:notify-system-on");
  await app.press("id:notify-back");
  await app.press("id:notify-raise");
  expect(screenTexts(app)).toContain("shown: requests:0");
  await app.press("id:notify-front");
  await app.waitFor("id:notify-permission-note", { state: "gone" });
  await app.press("id:notify-back");
  await app.press("id:notify-raise");
  await app.waitUntil(() => screenTexts(app).includes("shown:Checkout failed requests:0"));
  expect(screenTexts(app).join()).not.toContain(NOTE);
});
