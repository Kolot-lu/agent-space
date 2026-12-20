/**
 * Autonomy review shots. Needs KAS_SCREENSHOT_DIR and a real macos target.
 */
import process from "process";
import { open, test } from "nsh/test";

const OUT = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of autonomy controls", async () => {
  if (OUT === "") {
    return;
  }

  await shot("./autonomy-shot-topbar.tsx", "id:top-bar-autonomy", "top-bar-light.png", {
    height: 200,
    colorScheme: "light",
  });
  await shot("./autonomy-shot-topbar.tsx", "id:top-bar-autonomy", "top-bar-dark.png", {
    height: 200,
    colorScheme: "dark",
  });
  await shot(
    "./autonomy-shot-settings.tsx",
    "id:autonomy-settings",
    "settings-autonomy-light.png",
    { height: 900, colorScheme: "light" },
  );
  await shot(
    "./autonomy-shot-stopped.tsx",
    "id:feed-autonomy-banner",
    "settings-autonomy-stopped.png",
    { height: 900, colorScheme: "light" },
  );
  await shot(
    "./autonomy-shot-switcher.tsx",
    "id:top-bar-project-stopped-22222222-2222-4222-8222-222222222222",
    "switcher-stopped.png",
    { height: 500, colorScheme: "light" },
  );
});

async function shot(
  file: string,
  wait: string,
  name: string,
  opts: { readonly height: number; readonly colorScheme: "light" | "dark" },
): Promise<void> {
  const app = await open(file, {
    platform: "macos",
    width: 1100,
    height: opts.height,
    colorScheme: opts.colorScheme,
  });
  await app.waitFor(wait);
  try {
    await app.screenshot(`${OUT}/${name}`);
  } catch (error) {
    const text = error instanceof Error ? error.message : String(error);
    if (!text.includes("real platform")) {
      throw error;
    }
  }
}
