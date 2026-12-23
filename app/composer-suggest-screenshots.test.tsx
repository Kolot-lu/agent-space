/**
 * Review shots of the composer toolbar and the `@` / `/` popups.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test, type App } from "nsh/test";
import { screenTexts } from "./harness";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

async function openShot(scheme: "light" | "dark"): Promise<App> {
  const app = await open("./tests/test-composer-suggest.tsx", {
    platform: "macos",
    width: 720,
    height: 460,
    colorScheme: scheme,
  });
  await app.waitFor("id:shot-composer");
  return app;
}

async function shot(app: App, name: string, scheme: string): Promise<boolean> {
  try {
    await app.screenshot(`${SCREENSHOT_DIR}/composer-${name}-${scheme}.png`);
    return true;
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (message.includes("real platform")) {
      return false;
    }
    throw error;
  }
}

test("screenshots of the composer toolbar and suggestion popups", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    let app = await openShot(scheme);
    await app.waitFor("id:composer-model");
    if (!(await shot(app, "toolbar", scheme))) {
      return;
    }

    await app.press("id:composer-permission-mode");
    await app.waitFor("id:composer-permission-mode-option-auto");
    await shot(app, "permission-menu", scheme);

    app = await openShot(scheme);
    await app.type("id:shot-composer", "Ask @fr");
    await app.waitUntil(() => screenTexts(app).some((t) => t.includes("i18n/fr.json")));
    await shot(app, "mention", scheme);

    app = await openShot(scheme);
    await app.type("id:shot-composer", "/");
    await app.waitFor("id:shot-composer-suggestions");
    await shot(app, "slash", scheme);
  }
});
