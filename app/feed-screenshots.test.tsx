/**
 * Visual review shots for the grouped Feed transcript.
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

test("screenshots of feed transcript light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  const light = await open("./tests/test-feed-transcript.tsx", {
    platform: "macos",
    width: 720,
    height: 900,
    colorScheme: "light",
  });
  await light.waitFor("id:feed-transcript-root");
  await light.waitUntil(() =>
    light.texts().map(String).some((t) => t.includes("Second turn")),
  );
  const first = await takeOrSkip(() =>
    light.screenshot(`${SCREENSHOT_DIR}/feed-transcript-light.png`),
  );
  if (first === "skipped") {
    return;
  }

  const dark = await open("./tests/test-feed-transcript.tsx", {
    platform: "macos",
    width: 720,
    height: 900,
    colorScheme: "dark",
  });
  await dark.waitFor("id:feed-transcript-root");
  await dark.waitUntil(() =>
    dark.texts().map(String).some((t) => t.includes("Second turn")),
  );
  await dark.screenshot(`${SCREENSHOT_DIR}/feed-transcript-dark.png`);
});
