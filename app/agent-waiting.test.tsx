import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const BACKEND = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
const FRONTEND = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

test("agent rows and detail show waiting / running command lines", async () => {
  const app = await openHarness("./tests/test-agent-waiting.tsx");
  await app.waitFor("id:agent-waiting-root");
  await app.waitFor(`id:workspace-agent-waiting-${BACKEND}`);
  await app.waitFor(`id:workspace-agent-waiting-${FRONTEND}`);
  let texts = screenTexts(app);
  expect(texts).toContain("running:");
  expect(texts).toContain("cargo test");
  expect(texts).toContain("12/40");
  expect(texts).toContain("waiting:");
  expect(texts).toContain("pnpm test:e2e");
  expect(texts).toContain("queued #2");
  // Sidebar omits the queue reason; it must not appear until the detail header.
  expect(texts.some((t) => t.includes("RAM 88 %"))).toBe(false);
  expect(app.shows("id:workspace-detail-waiting")).toBe(true);

  await app.press(`id:workspace-agent-${FRONTEND}`);
  await app.waitFor("id:workspace-detail-waiting");
  texts = screenTexts(app);
  expect(texts.some((t) => t.includes("RAM 88 %"))).toBe(true);
});
