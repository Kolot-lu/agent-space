/**
 * Model stats review shots. Set `KAS_SCREENSHOT_DIR` and run with `--target macos`.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const SHOP = "11111111-1111-4111-8111-111111111111";

test("screenshots of the model stats page", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const light = await open("./stats-harness-shot.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await light.waitFor("id:stats-table");
  await light.press("id:stats-project");
  await light.press(`id:stats-project-option-${SHOP}`);
  await light.waitFor("id:stats-hint-frontend");
  await light.screenshot(`${SCREENSHOT_DIR}/stats-project-hint-light.png`);

  const dark = await open("./stats-harness-shot.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "dark",
  });
  await dark.waitFor("id:stats-table");
  await dark.press("id:stats-project");
  await dark.press(`id:stats-project-option-${SHOP}`);
  await dark.waitFor("id:stats-hint-frontend");
  await dark.screenshot(`${SCREENSHOT_DIR}/stats-project-hint-dark.png`);

  const all = await open("./stats-harness-shot.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await all.waitFor("id:stats-table");
  await all.press("id:stats-sort-tokens");
  await all.press("id:stats-sort-tokens");
  await all.screenshot(`${SCREENSHOT_DIR}/stats-all-tokens-asc-light.png`);

  const empty = await open("./stats-harness-shot-empty.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await empty.waitFor("id:stats-empty");
  await empty.screenshot(`${SCREENSHOT_DIR}/stats-empty-light.png`);
});
