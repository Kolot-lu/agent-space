import { expect, open, test } from "nsh/test";
import { wait } from "../../../api/fake-client";
import { appTexts } from "../../questions/question-test-texts";

async function openScreen(entry: string) {
  const app = await open(entry, { platform: "macos", width: 1100, height: 900 });
  await app.waitFor("id:notifications-settings");
  return app;
}

const log = (app: { texts: () => unknown[] }): string =>
  appTexts(app).find((t) => t.includes("requests:")) ?? "";

test("event switches round-trip through the daemon", async () => {
  const app = await openScreen("./harness-granted.tsx");
  await app.press("id:notify-event-task_done");
  await wait(100);
  expect(log(app)).toContain('"kind":"task_done","enabled":true');
  expect(appTexts(app).some((t) => t.includes("Notifications never contain secret values or code"))).toBe(true);
});

test("the OS switch of one device is local and never asks while the permission is granted", async () => {
  const app = await openScreen("./harness-granted.tsx");
  await app.press("id:notify-os-dev-vps");
  await wait(100);
  expect(log(app)).toContain("requests:0");
  expect(log(app)).toContain("off:dev-vps");
});

test("the permission is asked only from a user action", async () => {
  const app = await openScreen("./harness-default.tsx");
  expect(log(app)).toContain("requests:0");
  await app.press("id:notify-permission-request");
  await wait(100);
  expect(log(app)).toContain("requests:1");
});

test("a denied permission says so and offers no prompt", async () => {
  const app = await openScreen("./harness-denied.tsx");
  expect(appTexts(app)).toContain("Not allowed in system settings");
  expect(appTexts(app)).not.toContain("Turn on notifications");
  let refused = "";
  try {
    await app.press("id:notify-os-this-device");
  } catch (error) {
    refused = String(error);
  }
  expect(refused).toContain("disabled");
});

test("phone channels are not shown", async () => {
  const app = await openScreen("./harness-granted.tsx");
  const texts = appTexts(app).join("|");
  for (const word of ["ntfy", "Telegram", "Email"]) {
    expect(texts.includes(word)).toBe(false);
  }
});
