/**
 * Feed mid-stream with an attachment chip.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

async function takeOrSkip(shot: () => Promise<unknown>): Promise<"taken" | "skipped"> {
  try {
    await shot();
    return "taken";
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (message.includes("real platform")) {
      return "skipped";
    }
    throw error;
  }
}

async function openShot(colorScheme: "light" | "dark") {
  const app = await open("./src/features/workspace/feed/feed-shot-attach.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme,
  });
  await app.waitUntil(() =>
    app.texts().map(String).some((text) => text.includes("checkout total")),
  );
  await app.press("id:feed-composer-attach");
  await app.waitUntil(() =>
    app.texts().map(String).some((text) => text.includes("checkout-notes.txt")),
  );
  return app;
}

test("screenshots of Feed mid-stream with an attachment chip", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  const light = await openShot("light");
  const first = await takeOrSkip(() =>
    light.screenshot(`${SCREENSHOT_DIR}/feed-stream-attach-light.png`),
  );
  if (first === "skipped") {
    return;
  }
  const dark = await openShot("dark");
  await dark.screenshot(`${SCREENSHOT_DIR}/feed-stream-attach-dark.png`);
});
