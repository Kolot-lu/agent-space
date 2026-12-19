/**
 * Visual review shots for agent and project token usage.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const FRONTEND = "id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

async function takeOrSkip(
  shot: () => Promise<unknown>,
): Promise<"taken" | "skipped"> {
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

const SIZES = [
  { width: 1440, height: 900, tag: "1440", schemes: ["light", "dark"] as const },
  { width: 1100, height: 700, tag: "1100", schemes: ["light"] as const },
] as const;

test("screenshots of agent token chip and Feed project total", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const size of SIZES) {
    for (const scheme of size.schemes) {
      const feed = await open("./tests/test-token-usage-shot.tsx", {
        platform: "macos",
        width: size.width,
        height: size.height,
        colorScheme: scheme,
      });
      await feed.waitFor("id:feed-project-tokens");
      const feedShot = await takeOrSkip(() =>
        feed.screenshot(
          `${SCREENSHOT_DIR}/feed-tokens-${size.tag}-${scheme}.png`,
        ),
      );
      if (feedShot === "skipped") {
        return;
      }

      const detail = await open("./tests/test-token-usage-shot.tsx", {
        platform: "macos",
        width: size.width,
        height: size.height,
        colorScheme: scheme,
      });
      await detail.waitFor(FRONTEND);
      await detail.press(FRONTEND);
      await detail.waitFor("id:workspace-detail-tokens");
      await detail.screenshot(
        `${SCREENSHOT_DIR}/agent-tokens-${size.tag}-${scheme}.png`,
      );
    }
  }
});
