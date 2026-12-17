/**
 * Visual review shots for the memory guard (banner, ask dialog, resources).
 * Set `KAS_SCREENSHOT_DIR` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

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

const VIEWS = [
  {
    file: "./tests/test-memory-banner.tsx",
    wait: "memory-warn-banner",
    name: "banner",
  },
  {
    file: "./tests/test-memory-ask.tsx",
    wait: "memory-ask-dialog",
    name: "ask",
  },
  {
    file: "./tests/test-memory-resources.tsx",
    wait: "resources-settings",
    name: "resources",
  },
] as const;

const SIZES = [
  { width: 1440, height: 900, tag: "1440" },
  { width: 1100, height: 700, tag: "1100" },
] as const;

test("screenshots of memory guard in the real shell", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    for (const size of SIZES) {
      for (const view of VIEWS) {
        const app = await open(view.file, {
          platform: "macos",
          width: size.width,
          height: size.height,
          colorScheme: scheme,
        });
        await app.waitFor(`id:${view.wait}`);
        const result = await takeOrSkip(() =>
          app.screenshot(
            `${SCREENSHOT_DIR}/memory-guard-${view.name}-${size.tag}-${scheme}.png`,
          ),
        );
        if (result === "skipped") {
          return;
        }
      }
    }
  }
});
