/**
 * Visual review shots for the project Feed.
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

test("screenshots of the project feed", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  const light = await open("./feed-shot.tsx", {
    platform: "macos",
    width: 1100,
    height: 1100,
    colorScheme: "light",
  });
  await light.waitUntil(() =>
    light.texts().map(String).some((text) => text.includes("Catalog search")),
  );
  const first = await takeOrSkip(() =>
    light.screenshot(`${SCREENSHOT_DIR}/feed-light.png`),
  );
  if (first === "skipped") {
    return;
  }

  const dark = await open("./feed-shot.tsx", {
    platform: "macos",
    width: 1100,
    height: 1100,
    colorScheme: "dark",
  });
  await dark.waitUntil(() =>
    dark.texts().map(String).some((text) => text.includes("Catalog search")),
  );
  await dark.screenshot(`${SCREENSHOT_DIR}/feed-dark.png`);

  const stopped = await open("./feed-shot-stopped.tsx", {
    platform: "macos",
    width: 1100,
    height: 1100,
    colorScheme: "light",
  });
  await stopped.waitFor("id:feed-autonomy-banner");
  await stopped.screenshot(`${SCREENSHOT_DIR}/feed-stopped-light.png`);

  const empty = await open("./feed-shot-empty.tsx", {
    platform: "macos",
    width: 1100,
    height: 1100,
    colorScheme: "light",
  });
  await empty.waitFor("id:feed-empty");
  await empty.screenshot(`${SCREENSHOT_DIR}/feed-empty.png`);

  const preview = await open("./feed-preview-harness.tsx", {
    platform: "macos",
    width: 1300,
    height: 1000,
    colorScheme: "light",
  });
  await preview.waitFor("id:preview-shot-s1");
  await preview.screenshot(`${SCREENSHOT_DIR}/feed-preview.png`);
});
