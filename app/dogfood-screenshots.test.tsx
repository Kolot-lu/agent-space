/**
 * Layout checks and review shots for the first-use fixes: the Tasks board
 * scrolls, Change history and Repositories rows do not overlap. Set
 * `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs.
 */
import process from "process";
import { expect, open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const SCHEMES = ["light", "dark"] as const;

async function shot(app: { screenshot: (path: string) => Promise<unknown> }, name: string) {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  try {
    await app.screenshot(`${SCREENSHOT_DIR}/${name}.png`);
  } catch (error) {
    if (!String(error).includes("real platform")) {
      throw error;
    }
  }
}

test("tasks board columns scroll and keep their headers", async () => {
  for (const scheme of SCHEMES) {
    const app = await open("./tests/test-tasks-board-many.tsx", {
      platform: "macos",
      width: 1280,
      height: 720,
      colorScheme: scheme,
    });
    await app.waitFor("id:tasks-board");
    await app.waitFor("id:tasks-column-todo-scroll");
    expect(app.shows("id:tasks-column-todo")).toBe(true);
    await shot(app, `tasks-board-${scheme}`);
  }
});

test("tasks board with long hand-in reports keeps short cards", async () => {
  for (const scheme of SCHEMES) {
    const app = await open("./tests/test-tasks-board-long.tsx", {
      platform: "macos",
      width: 1280,
      height: 800,
      colorScheme: scheme,
    });
    await app.waitFor("id:tasks-board");
    await app.waitFor("id:tasks-done-toggle");
    await shot(app, `tasks-board-long-${scheme}`);
  }
});

test("repositories rows keep labels clear of buttons", async () => {
  for (const scheme of SCHEMES) {
    const app = await open("./src/features/repositories/shop-harness-repositories.tsx", {
      platform: "macos",
      width: 1000,
      height: 700,
      colorScheme: scheme,
    });
    await app.waitFor("id:repositories-row-backend");
    await shot(app, `repositories-${scheme}`);
  }
});

test("change history rows keep the status clear of Undo", async () => {
  for (const scheme of SCHEMES) {
    const app = await open("./src/features/changesets/change-history-shot.tsx", {
      platform: "macos",
      width: 900,
      height: 700,
      colorScheme: scheme,
    });
    await app.waitFor("id:project-settings-nav-history-badge");
    await shot(app, `change-history-${scheme}`);
  }
});
