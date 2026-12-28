/**
 * Multi-device shots. Set `KAS_SCREENSHOT_DIR` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

type App = Awaited<ReturnType<typeof open>>;

async function launch(entry: string, anchor: string, scheme: "light" | "dark"): Promise<App> {
  const app = await open(entry, { platform: "macos", width: 1280, height: 860, colorScheme: scheme });
  await app.waitFor(anchor);
  return app;
}

test("screenshots of the multi-device client", async () => {
  if (DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const shot = (name: string) => `${DIR}/${name}-${scheme}.png`;

    const switcher = await launch("./harness-switcher.tsx", "id:projects-device-p-vps", scheme);
    await switcher.press("id:device-switcher");
    await switcher.waitFor("id:device-switcher-menu");
    await switcher.screenshot(shot("switcher-all-devices"));

    const offline = await launch("./harness-offline.tsx", "id:device-offline-dev-home", scheme);
    await offline.screenshot(shot("offline-banner"));

    const synced = await launch("./harness-synced.tsx", "id:device-synced-dev-vps", scheme);
    await synced.screenshot(shot("reconnected-note"));

    const needs = await launch("./harness-needs-you.tsx", "id:top-bar-permissions", scheme);
    await needs.press("id:top-bar-permissions");
    await needs.waitFor("id:combined-needs-you");
    await needs.screenshot(shot("needs-you-combined"));

    const browse = await launch("./harness-new-remote.tsx", "id:projects-new", scheme);
    await browse.press("id:projects-new");
    await browse.waitFor("id:projects-create-remote-dir-shop-api");
    await browse.screenshot(shot("new-project-remote-browse"));

    const clone = await launch("./harness-new-remote.tsx", "id:projects-new", scheme);
    await clone.press("id:projects-new");
    await clone.waitFor("id:projects-create-remote");
    await clone.press("id:projects-create-remote-mode-clone");
    await clone.waitFor("id:projects-create-remote-url");
    await clone.type("id:projects-create-remote-url", "https://git.example.invalid/acme/billing.git");
    await clone.screenshot(shot("new-project-remote-clone"));
  }
});
