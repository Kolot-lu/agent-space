/**
 * Visual review shots for the Commands screen.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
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

const VIEWS = [
  { file: "./tests/test-commands.tsx", wait: "commands-root", name: "normal" },
  {
    file: "./tests/test-commands-empty.tsx",
    wait: "commands-finished-empty",
    name: "empty",
  },
  { file: "./tests/test-commands-busy.tsx", wait: "commands-queued-count", name: "busy" },
  {
    file: "./tests/test-commands-memory.tsx",
    wait: "commands-memory-banner",
    name: "memory",
  },
  {
    file: "./tests/test-commands-killed.tsx",
    wait: "commands-exit-cmd-fk",
    name: "killed",
  },
  {
    file: "./tests/test-commands-output.tsx",
    wait: "commands-log-cmd-fk",
    name: "output",
  },
] as const;

test("screenshots of Commands screen states", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    for (const view of VIEWS) {
      const app = await open(view.file, {
        platform: "macos",
        width: 1440,
        height: 1100,
        colorScheme: scheme,
      });
      await app.waitFor(`id:${view.wait}`);
      const result = await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/commands-${view.name}-${scheme}.png`),
      );
      if (result === "skipped") {
        return;
      }
    }
  }

  const shell = await open("./tests/test-workspace-chrome.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await shell.waitFor("id:workspace-nav-commands");
  await takeOrSkip(() =>
    shell.screenshot(`${SCREENSHOT_DIR}/commands-sidebar-light.png`),
  );
});
