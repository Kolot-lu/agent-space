/**
 * Visual review shots for Settings › Resources device profile.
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

test("screenshots of Resources device profile states", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const shots: readonly {
    readonly file: string;
    readonly wait: string;
    readonly name: string;
    readonly after?: (app: Awaited<ReturnType<typeof open>>) => Promise<void>;
  }[] = [
    {
      file: "./tests/test-resources-personal.tsx",
      wait: "id:resources-device",
      name: "personal-battery",
    },
    {
      file: "./tests/test-resources-dedicated.tsx",
      wait: "id:resources-use-detected",
      name: "dedicated-running",
    },
    {
      file: "./tests/test-resources-manual.tsx",
      wait: "id:resources-heavy-custom",
      name: "manual-custom",
    },
    {
      file: "./tests/test-resources-heavy.tsx",
      wait: "id:resources-background",
      name: "heavy-running",
    },
    {
      file: "./tests/test-resources-memlow.tsx",
      wait: "id:resources-background",
      name: "memory-low",
    },
    {
      file: "./tests/test-resources-personal.tsx",
      wait: "id:resources-device",
      name: "toast",
      after: async (app) => {
        await app.press("id:resources-profile-dedicated");
        await app.waitFor("id:resources-toast");
        await app.hover("id:resources-title");
      },
    },
  ];

  for (const shot of shots) {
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
      app.screenshot(`${SCREENSHOT_DIR}/${shot.name}-light.png`),
    );
    if (first === "skipped") {
      return;
    }
  }

  const dark = await open("./tests/test-resources-personal.tsx", {
    platform: "macos",
    width: 1280,
    height: 1280,
    colorScheme: "dark",
  });
  await dark.waitFor("id:resources-device");
  await dark.screenshot(`${SCREENSHOT_DIR}/personal-battery-dark.png`);
});
