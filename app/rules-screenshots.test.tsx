/**
 * Visual review shots for the Rules screen.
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

async function openRules(file: string, scheme: "light" | "dark") {
  return open(file, {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: scheme,
  });
}

test("screenshots of the Rules screen", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const light = await openRules("./tests/test-rules.tsx", "light");
  await light.waitFor("Use thiserror in libraries, anyhow only in the daemon");
  await light.press("Use thiserror in libraries, anyhow only in the daemon");
  await light.waitFor("id:rules-inspector-title");
  if (
    (await takeOrSkip(() =>
      light.screenshot(`${SCREENSHOT_DIR}/rules-active-inspector-light.png`),
    )) === "skipped"
  ) {
    return;
  }

  const dark = await openRules("./tests/test-rules.tsx", "dark");
  await dark.waitFor("Use thiserror in libraries, anyhow only in the daemon");
  await dark.press("Use thiserror in libraries, anyhow only in the daemon");
  await dark.waitFor("id:rules-inspector-title");
  await takeOrSkip(() =>
    dark.screenshot(`${SCREENSHOT_DIR}/rules-active-dark.png`),
  );

  const proposed = await openRules("./tests/test-rules.tsx", "light");
  await proposed.waitFor("id:rules-tabs-proposed");
  await proposed.press("id:rules-tabs-proposed");
  await proposed.waitFor("Never start e2e tests while another heavy suite runs");
  await takeOrSkip(() =>
    proposed.screenshot(`${SCREENSHOT_DIR}/rules-proposed-light.png`),
  );

  const conflicts = await openRules("./tests/test-rules.tsx", "light");
  await conflicts.waitFor("id:rules-tabs-conflicts");
  await conflicts.press("id:rules-tabs-conflicts");
  await conflicts.waitFor("Keep A");
  await takeOrSkip(() =>
    conflicts.screenshot(`${SCREENSHOT_DIR}/rules-conflicts-light.png`),
  );

  const stale = await openRules("./tests/test-rules.tsx", "light");
  await stale.waitFor("id:rules-tabs-stale");
  await stale.press("id:rules-tabs-stale");
  await stale.waitFor("id:rules-stale-footnote");
  await takeOrSkip(() =>
    stale.screenshot(`${SCREENSHOT_DIR}/rules-stale-light.png`),
  );

  const sheet = await openRules("./tests/test-rules.tsx", "light");
  await sheet.waitFor("id:rules-add");
  await sheet.press("id:rules-add");
  await sheet.waitFor("id:rules-sheet-title");
  await sheet.type("id:rules-sheet-title", "Use thiserror in libraries");
  await sheet.waitFor("id:rules-sheet-issues");
  await takeOrSkip(() =>
    sheet.screenshot(`${SCREENSHOT_DIR}/rules-add-duplicate-light.png`),
  );

  const empty = await openRules("./tests/test-rules-empty.tsx", "light");
  await empty.waitFor("id:rules-empty-active");
  await takeOrSkip(() =>
    empty.screenshot(`${SCREENSHOT_DIR}/rules-empty-active-light.png`),
  );

  const imported = await openRules("./tests/test-rules.tsx", "light");
  await imported.waitFor("id:rules-import-open");
  await imported.press("id:rules-import-open");
  await imported.waitFor("id:rules-import-list");
  await takeOrSkip(() =>
    imported.screenshot(`${SCREENSHOT_DIR}/rules-import-duplicate-light.png`),
  );

  const importedDark = await openRules("./tests/test-rules.tsx", "dark");
  await importedDark.waitFor("id:rules-import-open");
  await importedDark.press("id:rules-import-open");
  await importedDark.waitFor("id:rules-import-list");
  await importedDark.setColorScheme("dark");
  await takeOrSkip(() =>
    importedDark.screenshot(`${SCREENSHOT_DIR}/rules-import-dark.png`),
  );

  const noSources = await openRules("./tests/test-rules-no-sources.tsx", "light");
  await noSources.waitFor("id:rules-import-open");
  await noSources.press("id:rules-import-open");
  await noSources.waitFor("id:rules-import-empty");
  await takeOrSkip(() =>
    noSources.screenshot(`${SCREENSHOT_DIR}/rules-import-empty-light.png`),
  );

  const exported = await openRules("./tests/test-rules.tsx", "light");
  await exported.waitFor("id:rules-export-open");
  await exported.press("id:rules-export-open");
  await exported.waitFor("id:rules-export");
  await exported.waitFor("AGENTS.md");
  await takeOrSkip(() =>
    exported.screenshot(`${SCREENSHOT_DIR}/rules-export-light.png`),
  );
});
