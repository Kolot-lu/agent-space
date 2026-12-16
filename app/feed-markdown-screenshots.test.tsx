/**
 * Visual review shots for Markdown assistant replies in Feed.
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

test("screenshots of feed Markdown reply light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-feed-markdown.tsx", {
      platform: "macos",
      width: 720,
      height: 900,
      colorScheme: scheme,
    });
    await app.waitFor("id:feed-markdown-root");
    await app.waitUntil(() =>
      app
        .texts()
        .map(String)
        .some((t) => t.includes("What's in the folder")),
    );
    const result = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/feed-markdown-${scheme}.png`),
    );
    if (result === "skipped") {
      return;
    }
  }
});
