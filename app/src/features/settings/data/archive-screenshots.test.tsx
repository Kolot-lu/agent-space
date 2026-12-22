/**
 * Export and import review shots. Needs KAS_SCREENSHOT_DIR and a real macos target.
 */
import process from "process";
import { open, test } from "nsh/test";

const OUT = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();

const SHOTS: readonly (readonly [string, string, string])[] = [
  ["export-choose", "id:export-start", "export-sheet"],
  ["export-progress", "id:export-bar", "export-progress"],
  ["export-done", "id:export-done", "export-done"],
  ["import-pick", "id:import-path", "import-pick"],
  ["import-review", "id:import-dry-run", "import-review"],
  ["import-progress", "id:import-bar", "import-progress"],
  ["import-result", "id:import-result", "import-result"],
];

test("screenshots of the export and import sheets", async () => {
  if (OUT === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    for (const [view, wait, name] of SHOTS) {
      await shot(`./archive-shot-${view}.tsx`, wait, `${name}-${scheme}.png`, scheme);
    }
  }
});

async function shot(
  file: string,
  wait: string,
  name: string,
  colorScheme: "light" | "dark",
): Promise<void> {
  const app = await open(file, { platform: "macos", width: 1440, height: 900, colorScheme });
  await app.waitFor(wait);
  await app.screenshot(`${OUT}/${name}`);
}
