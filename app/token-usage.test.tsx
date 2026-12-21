import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const FRONTEND = "id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const DETAIL =
  "384k in · 52k out · 724k cache read · 40k cache write";

test("agent token chip is hidden while the total is 0", async () => {
  const app = await openHarness("./tests/test-token-usage.tsx");
  await app.waitFor("id:workspace-nav-feed");
  await app.press(FRONTEND);
  await app.waitFor("id:workspace-detail-name");
  expect(app.shows("id:workspace-detail-tokens")).toBe(false);
});

test("agent header chip shows the compact total and usage label", async () => {
  const app = await openHarness("./tests/test-token-usage.tsx");
  await app.waitFor("id:token-usage-load");
  await app.press("id:token-usage-load");
  await app.press(FRONTEND);
  await app.waitFor("id:workspace-detail-tokens");
  expect(screenTexts(app).some((text) => text.includes("1.2M"))).toBe(true);
  await app.waitFor(`label:${DETAIL}`);
  expect(app.shows(`label:${DETAIL}`)).toBe(true);
});

test("Feed project total sums agents and updates after agent_saved", async () => {
  const app = await openHarness("./tests/test-token-usage.tsx");
  await app.waitFor("id:feed-project-tokens");
  expect(screenTexts(app)).toContain("Tokens (all agents)");
  expect(screenTexts(app)).toContain("—");
  expect(screenTexts(app)).toContain("Agents have not reported token usage yet.");
  await app.press("id:token-usage-load");
  await app.waitUntil(() =>
    screenTexts(app).some((text) => text.includes("2.1M")),
  );
  await app.press("id:token-usage-bump");
  await app.waitUntil(() =>
    screenTexts(app).some((text) => text.includes("2.4M")),
  );
});
