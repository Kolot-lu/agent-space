/**
 * Visual review shots for Projects table/grid and sidebar project rows.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs
 * (`KAS_SCREENSHOT_DIR=… nsh test projects-screenshots.test.tsx --target macos`);
 * unset → skipped.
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

test("screenshots of Projects table, grid and sidebar", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const scheme of ["light", "dark"] as const) {
    const table = await open("./tests/test-projects.tsx", {
      platform: "macos",
      width: 1200,
      height: 800,
      colorScheme: scheme,
    });
    await table.waitFor("id:projects-table");
    const first = await takeOrSkip(() =>
      table.screenshot(`${SCREENSHOT_DIR}/projects-table-${scheme}.png`),
    );
    if (first === "skipped") {
      return;
    }
    await table.press("id:projects-layout-grid");
    await table.waitFor("id:projects-grid");
    await table.screenshot(`${SCREENSHOT_DIR}/projects-grid-${scheme}.png`);
  }

  for (const scheme of ["light", "dark"] as const) {
    const sidebar = await open("./tests/test-projects-sidebar.tsx", {
      platform: "macos",
      width: 480,
      height: 720,
      colorScheme: scheme,
    });
    await sidebar.waitFor("id:workspace-project-icon");
    await takeOrSkip(() =>
      sidebar.screenshot(`${SCREENSHOT_DIR}/projects-sidebar-${scheme}.png`),
    );
  }
});
