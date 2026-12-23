import { expect, open, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("each setup state shows its primary action", async () => {
  const app = await openHarness("./tests/test-providers.tsx", { width: 1200, height: 900 });
  expect(app.shows("id:providers-root")).toBe(true);
  expect(screenTexts(app)).toContain("Connect an AI provider");
  expect(app.shows("id:provider-card-claude-use")).toBe(true);
  expect(app.shows("id:provider-card-cursor-install")).toBe(true);
  expect(app.shows("id:providers-continue")).toBe(true);
});

test("Continue is present while no provider is ready", async () => {
  const app = await openHarness("./tests/test-providers.tsx", { width: 1200, height: 900 });
  expect(app.shows("id:providers-continue")).toBe(true);
  expect(screenTexts(app)).toContain("0 of 3 ready");
});

test("Continue enables when a provider is ready", async () => {
  const app = await openHarness("./tests/test-providers-ready.tsx", {
    width: 1200,
    height: 900,
  });
  expect(screenTexts(app)).toContain("2 of 3 ready");
  await app.press("id:providers-continue");
});

test("Install primary action is available on not_installed card", async () => {
  const app = await openHarness("./tests/test-providers.tsx", { width: 1200, height: 900 });
  expect(app.shows("id:provider-card-cursor-install")).toBe(true);
  await app.press("id:provider-card-cursor-install");
});

test("problem details expand and show a copyable command", async () => {
  const app = await openHarness("./tests/test-providers-problem.tsx", {
    width: 1200,
    height: 900,
  });
  await app.waitFor("id:provider-card-claude-fix");
  await app.press("id:provider-card-claude-details-toggle");
  await app.waitFor("id:provider-card-claude-details");
  expect(app.shows("id:provider-card-claude-fix-command")).toBe(true);
  await app.press("id:provider-card-claude-copy");
  expect(app.clipboard()).toBe("claude /login");
});

test("API key save shows an inline error from a fake failure", async () => {
  const app = await openHarness("./tests/test-providers-api-key.tsx", {
    width: 1200,
    height: 900,
  });
  await app.press("id:provider-card-claude-api-key");
  await app.waitFor("id:api-key-sheet");
  await app.type("id:api-key-input", "sk-bad");
  await app.press("id:api-key-save");
  await app.waitFor("id:api-key-error");
  expect(screenTexts(app)).toContain("Key rejected by the daemon.");
});
