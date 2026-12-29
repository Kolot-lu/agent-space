import { test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const CURSOR = "Read-only: Cursor cannot ask before each edit, so it changes no files";
const CLAUDE = "Every tool call waits for your answer in Needs you";

for (const [provider, hint] of [["cursor", CURSOR], ["claude", CLAUDE]] as const) {
  test(`the ${provider} selector of a new agent explains Ask me`, async () => {
    const app = await openHarness("./tests/test-read-only-hint.tsx", { width: 900, height: 700 });
    await app.waitFor(`id:${provider}-mode-control-manual`);
    await app.hover(`id:${provider}-mode-control-manual`);
    await app.waitUntil(() => screenTexts(app).includes(hint));
  });
}

test("a coordinator that will run on Cursor says so before it exists", async () => {
  const app = await openHarness("./tests/test-read-only-hint.tsx", { width: 900, height: 700 });
  await app.waitFor("id:composer-permission-mode");
  await app.press("id:composer-permission-mode");
  await app.waitUntil(() => screenTexts(app).includes(CURSOR));
});
