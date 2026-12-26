/**
 * Git card shots. Set `KAS_SCREENSHOT_DIR` and run with `--target macos` to save PNGs.
 */
import process from "process";
import { open, test } from "nsh/test";

const DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of the git card states", async () => {
  for (const scheme of DIR === "" ? [] : (["light", "dark"] as const)) {
    const app = await open("./git-card-harness-states.tsx", {
      width: 1160,
      height: 720,
      platform: "macos",
      colorScheme: scheme,
    });
    await app.waitFor("id:git-ready-edit");
    await app.screenshot(`${DIR}/git-card-states-${scheme}.png`);
  }
});
