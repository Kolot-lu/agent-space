/**
 * Visual review shots for the top bar in the real shell chrome.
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
    file: "./tests/test-top-bar-workspace.tsx",
    wait: "workspace-sidebar",
    name: "workspace",
  },
  {
    file: "./tests/test-top-bar-projects.tsx",
    wait: "projects-root",
    name: "projects",
  },
  {
    file: "./tests/test-top-bar-panic.tsx",
    wait: "panic-dialog-preview",
    name: "panic",
  },
  {
    file: "./tests/test-top-bar-switcher.tsx",
    wait: "top-bar-project-menu",
    name: "switcher",
  },
  {
    file: "./tests/test-top-bar-warn.tsx",
    wait: "top-bar-ram-value",
    name: "ram-warn",
  },
  {
    file: "./tests/test-top-bar-result.tsx",
    wait: "panic-result-line",
    name: "result",
  },
] as const;

const SIZES = [
  { width: 1440, height: 900, tag: "1440" },
  { width: 1100, height: 700, tag: "1100" },
] as const;

test("screenshots of top bar in the real shell", async () => {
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
            `${SCREENSHOT_DIR}/top-bar-${view.name}-${size.tag}-${scheme}.png`,
          ),
        );
        if (result === "skipped") {
          return;
        }
      }
    }
  }
});
