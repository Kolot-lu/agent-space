import process from "process";
import { expect, open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("the working indicator shows only while a turn runs", async () => {
  const running = await open("./working-indicator-running-shot.tsx", { platform: "macos", width: 700, height: 300 });
  await running.waitFor("id:chat-working");
  expect(running.shows("id:chat-working")).toBe(true);
  const idle = await open("./working-indicator-idle-shot.tsx", { platform: "macos", width: 700, height: 300 });
  await idle.waitFor("id:workspace-send-input");
  expect(idle.shows("id:chat-working")).toBe(false);
});

test("screenshots of the working indicator", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    for (const state of ["running", "idle"] as const) {
      const app = await open(`./working-indicator-${state}-shot.tsx`, { platform: "macos", width: 700, height: 300, colorScheme: scheme });
      await app.waitFor("id:workspace-send-input");
      await app.screenshot(`${SCREENSHOT_DIR}/chat-working-${state}-${scheme}.png`);
    }
  }
});
