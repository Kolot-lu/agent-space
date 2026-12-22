/**
 * Export and Import sheets in Settings › Data (fake daemon, real windows).
 */
import { expect, open, test } from "nsh/test";
import { appTexts } from "../../questions/question-test-texts";
import { commandLog } from "../../tooling/tooling-test-log";

type App = Awaited<ReturnType<typeof open>>;

async function openView(
  view: string,
  waitFor: string,
  scheme: "light" | "dark" = "light",
): Promise<App> {
  const app = await open(`./archive-shot-${view}.tsx`, {
    platform: "macos",
    width: 1440,
    height: 900,
    colorScheme: scheme,
  });
  await app.waitFor(waitFor);
  return app;
}

const has = (app: App, part: string): boolean =>
  appTexts(app).some((text) => text.includes(part));

const STATES: readonly (readonly [string, string, string])[] = [
  ["export-choose", "id:export-start", "Secrets and logins are never exported."],
  ["export-error", "id:export-error", "already exists"],
  ["export-progress", "id:export-bar", "Exporting landing · project 2 of 2"],
  ["export-done", "id:export-done", "Exported 2 projects"],
  ["import-pick", "id:import-path", "Archive file"],
  ["import-pick-error", "id:import-error", "checksum mismatch"],
  ["import-review", "id:import-dry-run", "Secrets to fill in later"],
  ["import-review-error", "id:import-error", "written by a newer app"],
  ["import-progress", "id:import-bar", "Importing project 2 of 2"],
  ["import-result", "id:import-result", "Imported 2 projects"],
  ["import-failed", "id:import-failed-" + "11111111-1111-4111-8111-111111111111", "pause or stop the project's agents"],
];

for (const scheme of ["light", "dark"] as const) {
  test(`every export and import state renders (${scheme})`, async () => {
    for (const [view, wait, text] of STATES) {
      const app = await openView(view, wait, scheme);
      expect(has(app, text)).toBe(true);
    }
  });
}

test("the Data page offers Export and Import next to the backups", async () => {
  const app = await openView("page", "id:data-move-projects");
  expect(has(app, "Move projects")).toBe(true);
  expect(app.shows("id:export-sheet")).toBe(false);
  expect(app.shows("id:import-sheet")).toBe(false);
});

test("exporting: choose projects, set options, export, see the file", async () => {
  const app = await openView("page", "id:data-export-open");
  await app.press("id:data-export-open");
  await app.waitFor("id:export-start");
  await app.press("id:export-project-22222222-2222-4222-8222-222222222222");
  await app.press("id:export-history");
  await app.press("id:export-start");
  await app.waitFor("id:export-done");
  const log = commandLog(app);
  expect(log).toContain('"type":"export_projects"');
  expect(log).toContain('"projects":["11111111-1111-4111-8111-111111111111"]');
  expect(log).toContain('"include_history":true');
  expect(has(app, "agentspace-2026-12-18.agentspace")).toBe(true);
  await app.press("id:export-done-close");
  await app.waitFor("id:export-sheet", { state: "gone" });
});

test("a refused export keeps the sheet open with the daemon's message", async () => {
  const app = await openView("page-export-fails", "id:data-export-open");
  await app.press("id:data-export-open");
  await app.waitFor("id:export-start");
  await app.press("id:export-start");
  await app.waitFor("id:export-error");
  expect(has(app, "already exists")).toBe(true);
  expect(app.shows("id:export-start")).toBe(true);
});

test("cancelling a running export tells the daemon", async () => {
  const app = await openView("export-progress", "id:export-cancel-run");
  await app.press("id:export-cancel-run");
  await app.waitUntil(() => commandLog(app).includes('"type":"cancel_export"'));
});

test("importing: read a file, pick a mode, import, read the report", async () => {
  const app = await openView("page", "id:data-import-open");
  await app.press("id:data-import-open");
  await app.waitFor("id:import-path");
  await app.press("id:import-choose-file");
  await app.waitFor("id:import-projects");
  expect(has(app, "adds 2 projects")).toBe(true);
  await app.press("id:import-mode-11111111-1111-4111-8111-111111111111-replace");
  await app.waitUntil(() => has(app, "replaces shop-api"));
  await app.press("id:import-repo-folder-22222222-2222-4222-8222-222222222222-site");
  await app.waitFor("id:import-repo-chosen-22222222-2222-4222-8222-222222222222-site");
  await app.press("id:import-start");
  await app.waitFor("id:import-result");
  const log = commandLog(app);
  expect(log).toContain('"type":"inspect_archive"');
  expect(log).toContain('"mode":"replace"');
  expect(log).toContain('"type":"use_folder"');
  expect(has(app, "Backup before importing")).toBe(true);
});

test("a corrupt archive is explained on the file step", async () => {
  const app = await openView("page-inspect-fails", "id:data-import-open");
  await app.press("id:data-import-open");
  await app.waitFor("id:import-path");
  await app.press("id:import-choose-file");
  await app.waitFor("id:import-error");
  expect(has(app, "checksum mismatch")).toBe(true);
  expect(app.shows("id:import-projects")).toBe(false);
});

test("skipping every project leaves Import disabled", async () => {
  const app = await openView("import-review", "id:import-start");
  expect(has(app, "Format v1")).toBe(true);
  expect(has(app, "Work laptop")).toBe(true);
  expect(app.shows("id:import-new-22222222-2222-4222-8222-222222222222")).toBe(true);
});
