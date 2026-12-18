/**
 * Visual review shots for Settings › Data.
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
  { file: "./tests/test-data-default.tsx", wait: "data-settings", name: "default" },
  {
    file: "./tests/test-data-confirm.tsx",
    wait: "data-restore-confirm",
    name: "confirm",
  },
  {
    file: "./tests/test-data-blocked.tsx",
    wait: "data-restore-blocked",
    name: "blocked",
  },
  {
    file: "./tests/test-data-restarting.tsx",
    wait: "data-restore-overlay",
    name: "restarting",
  },
  {
    file: "./tests/test-data-empty.tsx",
    wait: "data-backups-empty",
    name: "empty",
  },
] as const;

const SIZES = [
  { width: 1440, height: 900, tag: "1440" },
  { width: 1100, height: 700, tag: "1100" },
] as const;

test("screenshots of Settings Data in the real shell", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    for (const size of SIZES) {
      if (size.tag === "1100" && scheme === "dark") {
        continue;
      }
      for (const view of VIEWS) {
        if (size.tag === "1100" && view.name !== "default") {
          continue;
        }
        const app = await open(view.file, {
          platform: "macos",
          width: size.width,
          height: size.height,
          colorScheme: scheme,
        });
        await app.waitFor(`id:${view.wait}`);
        const result = await takeOrSkip(() =>
          app.screenshot(
            `${SCREENSHOT_DIR}/settings-data-${view.name}-${size.tag}-${scheme}.png`,
          ),
        );
        if (result === "skipped") {
          return;
        }
      }
    }
  }
});
