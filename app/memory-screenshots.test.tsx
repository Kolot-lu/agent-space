/**
 * Visual review shots for Memory semantic search and Settings › Data row.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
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

const MEMORY = [
  { file: "./tests/test-memory-off.tsx", wait: "memory-sem-card", name: "off" },
  {
    file: "./tests/test-memory-downloading.tsx",
    wait: "memory-sem-progress",
    name: "downloading",
  },
  {
    file: "./tests/test-memory-indexing.tsx",
    wait: "memory-sem-progress",
    name: "indexing",
  },
  {
    file: "./tests/test-memory-paused.tsx",
    wait: "memory-sem-paused-chip",
    name: "paused",
  },
  { file: "./tests/test-memory-ready.tsx", wait: "memory-sem-turn-off", name: "ready" },
  { file: "./tests/test-memory-failed.tsx", wait: "memory-sem-retry", name: "failed" },
] as const;

test("screenshots of Memory semantic states and Data row", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  for (const view of MEMORY) {
    const app = await open(view.file, {
      platform: "macos",
      width: 1440,
      height: 900,
      colorScheme: "light",
    });
    await app.waitFor(`id:${view.wait}`);
    const result = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/memory-${view.name}-light.png`),
    );
    if (result === "skipped") {
      return;
    }
  }

  const confirm = await open("./tests/test-memory-off.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await confirm.waitFor("id:memory-sem-turn-on");
  await confirm.press("id:memory-sem-turn-on");
  await confirm.waitFor("id:memory-sem-confirm");
  await takeOrSkip(() =>
    confirm.screenshot(`${SCREENSHOT_DIR}/memory-confirm-light.png`),
  );

  for (const scheme of ["light", "dark"] as const) {
    const off = await open("./tests/test-memory-off.tsx", {
      platform: "macos",
      width: 1440,
      height: 900,
      colorScheme: scheme,
    });
    await off.waitFor("id:memory-sem-card");
    if (scheme === "dark") {
      await takeOrSkip(() =>
        off.screenshot(`${SCREENSHOT_DIR}/memory-off-dark.png`),
      );
    }
    const indexing = await open("./tests/test-memory-indexing.tsx", {
      platform: "macos",
      width: 1440,
      height: 900,
      colorScheme: scheme,
    });
    await indexing.waitFor("id:memory-sem-progress");
    if (scheme === "dark") {
      await takeOrSkip(() =>
        indexing.screenshot(`${SCREENSHOT_DIR}/memory-indexing-dark.png`),
      );
    }
  }

  const dataOff = await open("./tests/test-data-sem-off.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await dataOff.waitFor("id:data-sem-row");
  await takeOrSkip(() =>
    dataOff.screenshot(`${SCREENSHOT_DIR}/data-sem-off-light.png`),
  );

  const dataDl = await open("./tests/test-data-sem-downloading.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await dataDl.waitFor("id:data-sem-bar");
  await takeOrSkip(() =>
    dataDl.screenshot(`${SCREENSHOT_DIR}/data-sem-downloading-light.png`),
  );

  const storage = await open("./tests/test-storage-resources.tsx", {
    platform: "macos",
    width: 1280,
    height: 900,
    colorScheme: "light",
  });
  await storage.waitFor("id:resources-storage-title");
  await takeOrSkip(() =>
    storage.screenshot(`${SCREENSHOT_DIR}/storage-progress-light.png`),
  );
});
