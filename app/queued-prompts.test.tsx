import { expect, test, type App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const STRIP = "workspace-send-input-queue";

function lastCommand(app: App): string {
  const line = screenTexts(app).find((t) => t.startsWith("last:"));
  return line?.slice("last:".length) ?? "";
}

test("queued messages show above the composer while the turn runs", async () => {
  const app = await openHarness("./tests/test-queued-prompts-working.tsx");
  await app.waitFor(`id:${STRIP}-item-2`);
  expect(screenTexts(app)).toContain("Queued · sends when the turn ends");
  expect(screenTexts(app)).toContain("Also cover the empty-state copy in the settings page.");
  expect(app.shows(`id:${STRIP}-send-now`)).toBe(false);
  expect(app.shows("id:workspace-send")).toBe(true);
  expect(app.shows("id:workspace-composer-stop")).toBe(true);
});

test("a queued message can be edited and removed before it is sent", async () => {
  const app = await openHarness("./tests/test-queued-prompts-working.tsx");
  await app.waitFor(`id:${STRIP}-item-1`);
  await app.press(`id:${STRIP}-item-1-edit`);
  await app.waitFor(`id:${STRIP}-item-1-input`);
  await app.type(`id:${STRIP}-item-1-input`, " Thanks.");
  await app.press(`id:${STRIP}-item-1-save`);
  await app.waitUntil(() => lastCommand(app) === "update_queued_prompt");
  await app.waitUntil(() => !app.shows(`id:${STRIP}-item-1-input`));
  await app.press(`id:${STRIP}-item-2-remove`);
  await app.waitUntil(() => !app.shows(`id:${STRIP}-item-2`));
  expect(lastCommand(app)).toBe("remove_queued_prompt");
});

test("after Stop the queue stays and Send now delivers it", async () => {
  const app = await openHarness("./tests/test-queued-prompts-idle.tsx");
  await app.waitFor(`id:${STRIP}-send-now`);
  expect(screenTexts(app)).toContain("Queued · waiting for you to send");
  await app.press(`id:${STRIP}-send-now`);
  await app.waitUntil(() => !app.shows(`id:${STRIP}`));
  expect(lastCommand(app)).toBe("send_queued_now");
});

test("a message sent while the agent works says it was queued", async () => {
  const app = await openHarness("./tests/test-queued-prompts-working.tsx");
  await app.waitFor("id:workspace-send-input");
  await app.type("id:workspace-send-input", "one more thing");
  await app.press("id:workspace-send");
  await app.waitFor("id:workspace-send-input-notice");
  expect(screenTexts(app)).toContain("Queued (#3) · sends when the turn ends");
});

test("the coordinator can be written to while its turn runs and the message is queued", async () => {
  const app = await openHarness("./tests/test-feed-queue.tsx");
  await app.waitFor("id:feed-composer");
  await app.type("id:feed-composer", "one more thing");
  await app.press("id:feed-send");
  await app.waitFor("id:feed-composer-queue-item-1");
  expect(screenTexts(app)).toContain("Queued (#1) · sends when the turn ends");
  expect(screenTexts(app)).toContain("one more thing");
  expect(app.value("id:feed-composer")).toBe("");
});
