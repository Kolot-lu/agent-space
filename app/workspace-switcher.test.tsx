import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("Cmd+K opens switcher; typing filters; Enter selects; Esc closes", async () => {
  const app = await openHarness("./tests/test-agent-nav.tsx");
  await app.waitFor("id:agent-nav-root");
  await app.waitFor("id:agent-nav-selected-feed");
  await app.keyboard.press("mod+k");
  await app.waitFor("id:quick-switcher");
  expect(screenTexts(app)).toContain("Feed");
  expect(screenTexts(app)).toContain("coordinator");
  await app.keyboard.press("f");
  await app.keyboard.press("r");
  await app.keyboard.press("o");
  await app.keyboard.press("n");
  await app.keyboard.press("t");
  await app.waitUntil(() => screenTexts(app).includes("frontend"));
  await app.keyboard.press("enter");
  await app.waitFor("id:quick-switcher", { state: "gone" });
  await app.waitFor("id:agent-nav-selected-frontend");
  await app.keyboard.press("mod+k");
  await app.waitFor("id:quick-switcher");
  await app.keyboard.press("escape");
  await app.waitFor("id:quick-switcher", { state: "gone" });
});

test("Cmd+2 selects the second agent", async () => {
  const app = await openHarness("./tests/test-agent-nav.tsx");
  await app.waitFor("id:agent-nav-root");
  await app.waitFor("id:agent-nav-selected-feed");
  await app.keyboard.press("mod+2");
  await app.waitFor("id:agent-nav-selected-backend");
});
