/**
 * Visual review shots for Project › Storage and Resources.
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

test("screenshots of Storage states and Resources summary", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const shots: readonly {
    readonly file: string;
    readonly wait: string;
    readonly scheme?: "light" | "dark";
    readonly after?: (app: Awaited<ReturnType<typeof open>>) => Promise<void>;
  }[] = [
    { file: "./tests/test-storage-normal.tsx", wait: "id:storage-total" },
    { file: "./tests/test-storage-scanning.tsx", wait: "id:storage-scanning" },
    { file: "./tests/test-storage-empty.tsx", wait: "id:storage-empty" },
    {
      file: "./tests/test-storage-normal.tsx",
      wait: "id:storage-free-safe",
      after: async (app) => {
        await app.press("id:storage-free-safe");
        await app.waitFor("id:storage-toast");
      },
    },
    {
      file: "./tests/test-storage-normal.tsx",
      wait: "id:storage-cleanup-menu",
      after: async (app) => {
        await app.press("id:storage-cleanup-menu");
        await app.waitFor("text:/Also remove auto items/");
      },
    },
    {
      file: "./tests/test-storage-normal.tsx",
      wait: "id:storage-ask-remove-w3",
      after: async (app) => {
        await app.press("id:storage-ask-remove-w3");
        await app.waitFor("id:storage-confirm-w3");
      },
    },
    {
      file: "./tests/test-storage-normal.tsx",
      wait: "id:storage-remove-w1",
      after: async (app) => {
        await app.press("id:storage-remove-w1");
        await app.waitFor("id:storage-typed-input");
        await app.type("id:storage-typed-input", "catalog-fixtures");
        await app.waitUntil(
          () => app.value("id:storage-typed-input") === "catalog-fixtures",
        );
      },
    },
    {
      file: "./tests/test-storage-normal.tsx",
      wait: "id:storage-change-location",
      after: async (app) => {
        await app.press("id:storage-change-location");
        await app.waitFor("id:storage-location-input");
        await app.clear("id:storage-location-input");
        await app.type("id:storage-location-input", "kas-storage/shop-api");
        await app.press("id:storage-location-move");
        await app.waitFor("id:storage-location-error");
      },
    },
    { file: "./tests/test-storage-warn.tsx", wait: "id:storage-disk-banner" },
    { file: "./tests/test-storage-paused.tsx", wait: "id:storage-disk-banner" },
    {
      file: "./tests/test-storage-paused-dedicated.tsx",
      wait: "id:storage-disk-banner",
    },
    {
      file: "./tests/test-storage-resources.tsx",
      wait: "id:resources-storage-title",
    },
  ];

  const names = [
    "storage-normal",
    "storage-scanning",
    "storage-empty",
    "storage-cleaned",
    "storage-menu",
    "storage-askConfirm",
    "storage-typedConfirm",
    "storage-changeLoc",
    "storage-warn",
    "storage-paused",
    "storage-pausedDedicated",
    "storage-resources",
  ];

  for (let index = 0; index < shots.length; index += 1) {
    const shot = shots[index]!;
    const app = await open(shot.file, {
      platform: "macos",
      width: 1280,
      height: 1280,
      colorScheme: "light",
    });
    await app.waitFor(shot.wait);
    if (shot.after != null) {
      await shot.after(app);
    }
    const first = await takeOrSkip(() =>
      app.screenshot(`${SCREENSHOT_DIR}/${names[index]}-light.png`),
    );
    if (first === "skipped") {
      return;
    }
  }

  for (const name of ["normal", "warn"] as const) {
    const file =
      name === "warn"
        ? "./tests/test-storage-warn.tsx"
        : "./tests/test-storage-normal.tsx";
    const wait = name === "warn" ? "id:storage-disk-banner" : "id:storage-total";
    const app = await open(file, {
      platform: "macos",
      width: 1280,
      height: 1280,
      colorScheme: "dark",
    });
    await app.waitFor(wait);
    await app.screenshot(`${SCREENSHOT_DIR}/storage-${name}-dark.png`);
  }

  const resources = await open("./tests/test-storage-resources.tsx", {
    platform: "macos",
    width: 1280,
    height: 1280,
    colorScheme: "dark",
  });
  await resources.waitFor("id:resources-storage-title");
  await resources.screenshot(`${SCREENSHOT_DIR}/storage-resources-dark.png`);
});
