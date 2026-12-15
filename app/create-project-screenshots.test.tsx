/**
 * Visual review shots for the New project sheet.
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

async function shot(
  path: string,
  file: string,
  waitId: string,
  scheme: "light" | "dark" = "light",
): Promise<"taken" | "skipped"> {
  const app = await open(path, {
    platform: "macos",
    width: 800,
    height: 1000,
    colorScheme: scheme,
  });
  await app.waitFor(waitId);
  return takeOrSkip(() => app.screenshot(`${SCREENSHOT_DIR}/${file}`));
}

test("screenshots of New project sheet states", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const first = await shot(
    "./tests/test-create-sheet-empty.tsx",
    "new-project-empty-light.png",
    "id:projects-create-choose",
  );
  if (first === "skipped") {
    return;
  }

  await shot(
    "./tests/test-create-sheet-git.tsx",
    "new-project-git-light.png",
    "id:projects-create-scan-title",
    "light",
  );
  await shot(
    "./tests/test-create-sheet-git.tsx",
    "new-project-git-dark.png",
    "id:projects-create-scan-title",
    "dark",
  );
  await shot(
    "./tests/test-create-sheet-multi.tsx",
    "new-project-multi-light.png",
    "id:projects-create-scan-title",
  );
  await shot(
    "./tests/test-create-sheet-nocommits.tsx",
    "new-project-nocommits-light.png",
    "id:projects-create-first-commit",
  );
  await shot(
    "./tests/test-create-sheet-nocommits-pending.tsx",
    "new-project-nocommits-pending-light.png",
    "id:projects-create-first-commit-pending",
  );
  await shot(
    "./tests/test-create-sheet-plain.tsx",
    "new-project-plain-light.png",
    "id:projects-create-scan-help",
  );
});
