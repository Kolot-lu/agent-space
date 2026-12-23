/**
 * Review shots of the update banner, Settings and mismatch states.
 * Needs KAS_SCREENSHOT_DIR and a real macos target; skipped without it.
 */
import process from "process";
import { open, test } from "nsh/test";

const OUT = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

const BANNERS = [
  "ready", "ready-manual", "draining", "force-confirm", "downloading", "applying", "applied",
  "applied-partial", "rolled-back", "failed", "app-only", "error-line",
] as const;
const SETTINGS = ["settings", "settings-manual", "settings-cannot-install"] as const;
const PARTS = ["mismatch-older", "mismatch-newer", "device-full", "device-view-only", "device-incompatible"] as const;

type Shot = readonly [name: string, width: number, height: number];

const GROUPS: Readonly<Record<string, readonly Shot[]>> = {
  banners: BANNERS.map((v): Shot => [v, 1200, 220]),
  settings: SETTINGS.map((v): Shot => [v, 1100, 760]),
  parts: PARTS.map((v): Shot => [v, 1200, v.startsWith("device") ? 420 : 160]),
};

for (const scheme of ["light", "dark"] as const) {
  for (const [group, shots] of Object.entries(GROUPS)) {
    test(`screenshots of the update ${group}, ${scheme}`, async () => {
      if (OUT === "") {
        return;
      }
      for (const [name, width, height] of shots) {
        const app = await open(`./shot-${name}.tsx`, { platform: "macos", width, height, colorScheme: scheme });
        await app.waitFor("id:updates-harness");
        await app.wait(250);
        await app.screenshot(`${OUT}/update-${name}-${scheme}.png`);
      }
    });
  }
}
