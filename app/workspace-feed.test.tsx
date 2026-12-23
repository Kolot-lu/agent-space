import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("Feed with no coordinator shows empty state and sends SendToCoordinator", async () => {
  const app = await openHarness("./tests/test-feed.tsx");
  await app.waitFor("id:feed-empty");
  expect(screenTexts(app)).toContain("Send a message to start the coordinator");
  await app.type("id:feed-composer", "start please");
  await app.press("id:feed-send");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("|start please")));
  const log = screenTexts(app).find((t) => t.includes("|start please"));
  expect(log).toContain("11111111-1111-4111-8111-111111111111|start please");
});

test("Feed with coordinator shows its activity stream", async () => {
  const app = await openHarness("./tests/test-feed.tsx");
  await app.waitFor("id:feed-harness-load-coord");
  await app.press("id:feed-harness-load-coord");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t.includes("coord-stream-hello")),
  );
  expect(screenTexts(app).some((t) => t.includes("coord-stream-hello"))).toBe(true);
});

test("Feed without coordinator sends Full auto as permission_mode", async () => {
  const app = await openHarness("./tests/test-permission-mode.tsx");
  await app.press("id:composer-permission-mode");
  await app.waitFor("id:composer-permission-mode-option-auto");
  await app.press("id:composer-permission-mode-option-auto");
  await app.type("id:feed-composer", "go auto");
  await app.press("id:feed-send");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("|go auto|auto")));
  expect(screenTexts(app).some((t) => t.includes("|go auto|auto"))).toBe(true);
});

test("Feed without coordinator omits permission_mode for default Ask me", async () => {
  const app = await openHarness("./tests/test-permission-mode.tsx");
  await app.waitFor("id:feed-composer");
  await app.type("id:feed-composer", "start default");
  await app.press("id:feed-send");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("|start default")));
  const log = screenTexts(app).find((t) => t.includes("|start default"));
  expect(log).toBeTruthy();
  expect(log).not.toContain("|start default|");
});

test("Feed with coordinator sends set_permission_mode and updates on agent_saved", async () => {
  const app = await openHarness("./tests/test-permission-mode.tsx");
  await app.waitFor("id:perm-mode-load-workers");
  await app.press("id:perm-mode-load-workers");
  await app.press("id:composer-permission-mode");
  await app.waitFor("id:composer-permission-mode-option-auto");
  await app.press("id:composer-permission-mode-option-auto");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t.includes("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb|auto")),
  );
  expect(screenTexts(app).some((t) => t.includes("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb|auto"))).toBe(
    true,
  );
  await app.waitUntil(() => screenTexts(app).includes("Full auto"));
});

test("Feed set_permission_mode failure keeps old value and shows error", async () => {
  const app = await openHarness("./tests/test-permission-mode.tsx");
  await app.waitFor("id:perm-mode-load-workers");
  await app.press("id:perm-mode-load-workers");
  await app.waitFor("id:perm-mode-fail-next");
  await app.press("id:perm-mode-fail-next");
  await app.press("id:composer-permission-mode");
  await app.waitFor("id:composer-permission-mode-option-auto");
  await app.press("id:composer-permission-mode-option-auto");
  await app.waitFor("id:composer-permission-mode-error");
  expect(screenTexts(app)).toContain("permission mode update failed");
  expect(screenTexts(app)).toContain("Ask me");
});
