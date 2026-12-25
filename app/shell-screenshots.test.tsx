/**
 * Visual review shots of the one-layout shell: every page beside the sidebar.
 * Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";
import type { App } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

type Shot = {
  readonly name: string;
  readonly file: string;
  readonly wait: string;
  readonly after?: (app: App) => Promise<void>;
};

const SHOTS: readonly Shot[] = [
  { name: "projects", file: "./tests/test-shell-pages-projects.tsx", wait: "id:projects-root" },
  { name: "settings", file: "./tests/test-shell-pages-settings.tsx", wait: "id:app-settings-shell" },
  { name: "providers", file: "./tests/test-shell-pages-providers.tsx", wait: "id:providers-page-title" },
  { name: "commands", file: "./tests/test-shell-pages-commands.tsx", wait: "id:commands-root" },
  {
    name: "agents",
    file: "./tests/test-shell-pages-workspace.tsx",
    wait: "id:feed-root",
    after: async (app) => {
      await app.press("id:workspace-nav-agents");
      await app.waitFor("id:agents-page-table");
    },
  },
  { name: "feed", file: "./tests/test-shell-pages-workspace.tsx", wait: "id:feed-root" },
  { name: "no-project", file: "./tests/test-shell-pages-none.tsx", wait: "id:projects-root" },
  {
    name: "devices-open",
    file: "./src/shell/devices/harness-sidebar.tsx",
    wait: "id:device-switcher",
    after: async (app) => {
      await app.press("id:device-switcher");
      await app.waitFor("id:device-switcher-menu");
    },
  },
  {
    name: "sidebar-devices-open",
    file: "./tests/test-shell-pages-workspace.tsx",
    wait: "id:feed-root",
    after: async (app) => {
      await app.press("id:device-switcher");
      await app.waitFor("id:device-switcher-menu");
    },
  },
];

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

test("screenshots of the shell pages light and dark", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const shot of SHOTS) {
    for (const scheme of ["light", "dark"] as const) {
      const app = await open(shot.file, {
        platform: "macos",
        width: 1440,
        height: 900,
        colorScheme: scheme,
      });
      await app.waitFor(shot.wait);
      await shot.after?.(app);
      await new Promise((resolve) => setTimeout(resolve, 300));
      const result = await takeOrSkip(() =>
        app.screenshot(`${SCREENSHOT_DIR}/shell-${shot.name}-${scheme}.png`),
      );
      if (result === "skipped") {
        return;
      }
    }
  }
});
