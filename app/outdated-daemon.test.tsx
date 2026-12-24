import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("outdated banner text is visible and Restart now opens confirmation", async () => {
  const app = await openHarness("./tests/test-outdated-daemon.tsx", {
    height: 800,
  });
  await app.waitFor("id:outdated-daemon-banner");
  const texts = screenTexts(app);
  expect(
    texts.some((text) =>
      text.includes("Agents are still running on the previous version"),
    ),
  ).toBe(true);
  expect(
    texts.some((text) =>
      text.includes("It restarts by itself when no agent is working"),
    ),
  ).toBe(true);
  expect(app.shows("id:outdated-daemon-confirm")).toBe(false);
  await app.press("id:outdated-daemon-restart-now");
  await app.waitFor("id:outdated-daemon-confirm");
  expect(app.shows("id:outdated-daemon-confirm-title")).toBe(true);
  expect(
    screenTexts(app).some((text) =>
      text.includes("Running agents, commands and merges will be stopped"),
    ),
  ).toBe(true);
  await app.press("id:outdated-daemon-confirm-cancel");
  await app.waitUntil(() => !app.shows("id:outdated-daemon-confirm"));
  expect(app.shows("id:outdated-daemon-banner")).toBe(true);
});
