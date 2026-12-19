/**
 * Visual review shots for the top-bar usage popover.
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

const ALL_VIEWS = [
  {
    file: "./tests/test-usage-button.tsx",
    wait: "top-bar-usage",
    name: "button",
    openPopover: false,
  },
  {
    file: "./tests/test-usage-popover.tsx",
    wait: "top-bar-usage",
    name: "popover",
    openPopover: true,
  },
  {
    file: "./tests/test-usage-warn.tsx",
    wait: "top-bar-usage",
    name: "warn",
    openPopover: true,
  },
] as const;

const SIZES = [
  { width: 1440, height: 900, tag: "1440" },
  { width: 1100, height: 700, tag: "1100" },
] as const;

test("screenshots of the usage popover in the real shell", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    for (const size of SIZES) {
      if (size.tag === "1100" && scheme === "dark") {
        continue;
      }
      for (const view of ALL_VIEWS) {
        const app = await open(view.file, {
          platform: "macos",
          width: size.width,
          height: size.height,
          colorScheme: scheme,
        });
        await app.waitFor(`id:${view.wait}`);
        if (view.openPopover) {
          await app.press("id:top-bar-usage");
          await app.waitFor("id:top-bar-usage-popover");
        }
        const result = await takeOrSkip(() =>
          app.screenshot(
            `${SCREENSHOT_DIR}/usage-${view.name}-${size.tag}-${scheme}.png`,
          ),
        );
        if (result === "skipped") {
          return;
        }
      }
    }
  }
});
