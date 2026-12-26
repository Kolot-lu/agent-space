/**
 * Usage & limits review shots. Set `KAS_SCREENSHOT_DIR` and run with `--target macos`.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

test("screenshots of the usage page, editor, empty state and popover", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const light = await open("./usage-harness-shot.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await light.waitFor("id:usage-budget-banner");
  await light.screenshot(`${SCREENSHOT_DIR}/usage-light.png`);

  const dark = await open("./usage-harness-shot.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "dark",
  });
  await dark.waitFor("id:usage-budget-banner");
  await dark.screenshot(`${SCREENSHOT_DIR}/usage-dark.png`);

  const editor = await open("./usage-harness-shot.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await editor.waitFor("id:usage-budget-add");
  await editor.press("id:usage-budget-add");
  await editor.waitFor("id:usage-editor");
  await editor.press("id:usage-editor-scope");
  await editor.press("id:usage-editor-scope-option-role");
  await editor.waitFor("id:usage-editor-project");
  await editor.press("id:usage-editor-project");
  await editor.press(
    "id:usage-editor-project-option-11111111-1111-4111-8111-111111111111",
  );
  await editor.waitFor("id:usage-editor-role");
  await editor.press("id:usage-editor-role");
  await editor.press("id:usage-editor-role-option-backend");
  await editor.type("id:usage-editor-max", "0");
  await editor.press("id:usage-editor-save");
  await editor.waitFor("id:usage-editor-max-error");
  await editor.screenshot(`${SCREENSHOT_DIR}/usage-editor-error-light.png`);

  const empty = await open("./usage-harness-shot-empty.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await empty.waitFor("id:usage-table-empty");
  await empty.screenshot(`${SCREENSHOT_DIR}/usage-empty-light.png`);

  const popover = await open("./usage-harness-popover.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "light",
  });
  await popover.waitFor("id:top-bar-usage");
  await popover.press("id:top-bar-usage");
  await popover.waitFor("id:top-bar-usage-today");
  await popover.screenshot(`${SCREENSHOT_DIR}/usage-popover-light.png`);

  const popoverDark = await open("./usage-harness-popover.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: "dark",
  });
  await popoverDark.waitFor("id:top-bar-usage");
  await popoverDark.press("id:top-bar-usage");
  await popoverDark.waitFor("id:top-bar-usage-today");
  await popoverDark.screenshot(`${SCREENSHOT_DIR}/usage-popover-dark.png`);
});
