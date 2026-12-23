import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("paused agent enables Resume and disables Pause", async () => {
  const app = await openHarness("./tests/test-workspace-paused.tsx");
  expect(app.enabled("id:workspace-resume")).toBe(true);
  expect(app.enabled("id:workspace-pause")).toBe(false);
  expect(app.enabled("id:workspace-stop")).toBe(true);
  expect(screenTexts(app)).toContain("Paused");
});

test("running coordinator enables Pause and disables Resume", async () => {
  const app = await openHarness("./tests/test-workspace-static.tsx");
  expect(app.enabled("id:workspace-pause")).toBe(true);
  expect(app.enabled("id:workspace-resume")).toBe(false);
});

test("send calls SendInput with the typed text", async () => {
  const app = await openHarness("./tests/test-workspace.tsx");
  await app.waitFor("id:workspace-nav-feed");
  await app.press("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.waitFor("id:workspace-send-input");
  // Running agents show Stop instead of Send; pause so Send is available.
  await app.press("id:workspace-pause");
  await app.waitFor("id:workspace-send");
  await app.type("id:workspace-send-input", "hello workers");
  await app.press("id:workspace-send");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("|hello workers")));
  const sendLog = screenTexts(app).find((t) => t.includes("|hello workers"));
  expect(sendLog).toBeTruthy();
  expect(sendLog).toContain("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa|hello workers");
});

test("live agent_saved event updates the sidebar row", async () => {
  const app = await openHarness("./tests/test-workspace.tsx");
  await app.waitFor("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.press("id:workspace-sim-running");
  await app.press("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.waitFor("id:workspace-detail-status");
  await app.waitUntil(() => screenTexts(app).includes("Running"));
  expect(screenTexts(app)).toContain("frontend");
  expect(screenTexts(app)).toContain("Running");
});

test("agent detail shows permission mode for running and hides for stopped", async () => {
  const app = await openHarness("./tests/test-permission-mode.tsx");
  await app.waitFor("id:perm-mode-load-workers");
  await app.press("id:perm-mode-load-workers");
  await app.waitFor("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.press("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.press("id:composer-permission-mode");
  await app.waitFor("id:composer-permission-mode-option-auto");
  await app.press("id:composer-permission-mode-option-auto");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t.includes("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa|auto")),
  );
  expect(screenTexts(app).some((t) => t.includes("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa|auto"))).toBe(
    true,
  );
  await app.waitFor("id:composer-permission-mode");
  await app.press("id:workspace-stop");
  await app.waitFor("id:composer-permission-mode", { state: "gone" });
  expect(app.shows("id:composer-permission-mode")).toBe(false);
});
