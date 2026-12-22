import { expect, open, test } from "nsh/test";
import { commandLog } from "../../tooling/tooling-test-log";

async function launch() {
  const app = await open("./harness-main.tsx", { platform: "macos", width: 1280, height: 900 });
  await app.waitFor("id:template-card-starter-rust");
  return app;
}

test("tabs filter the gallery and imported ones can be removed", async () => {
  const app = await launch();
  await app.waitFor("Rust service (axum + Postgres)");
  await app.waitFor("team/backend-standards");
  await app.press("id:templates-tabs-imported");
  await app.waitFor("id:template-card-imported-standards");
  await app.press("id:template-remove");
  await app.waitFor("id:templates-empty");
  await app.waitFor("No imported templates yet");
});

test("detail shows roles, rules and tools of the selected card", async () => {
  const app = await launch();
  await app.waitFor("3 roles · 7 rules · 1 MCP · 1 skill");
  await app.waitFor("id:template-apply");
  await app.waitFor("coordinator");
  await app.waitFor("RULES · 7");
  await app.press("id:template-card-starter-rust");
  await app.waitFor("Rust service (axum + Postgres)");
});

test("apply shows + ~ = lines with the summary, applies and reports", async () => {
  const app = await launch();
  await app.press("id:template-apply");
  await app.waitFor("id:apply-changes");
  await app.waitFor("3 changes · 3 skipped");
  await app.waitFor("Apply 3 changes");
  await app.waitFor("2 duplicates skipped");
  await app.press("id:apply-confirm");
  await app.waitFor("id:apply-result");
  await app.waitFor("2 applied · 1 waiting for your approval · 3 skipped");
  await app.waitFor("needs secret DATABASE_URL");
  expect(commandLog(app)).toContain('"type":"apply_template"');
});

test("export sheet saves a template file for the current project", async () => {
  const app = await launch();
  await app.press("id:templates-export");
  await app.waitFor("id:template-export-sheet");
  await app.waitFor("shop-api.kastemplate");
  await app.press("id:template-export-save");
  await app.waitFor("id:template-export-done");
  expect(commandLog(app)).toContain('"type":"export_project_template"');
});

test("import from git needs a URL, then adds and selects the template", async () => {
  const app = await launch();
  await app.press("id:templates-import-git");
  await app.waitFor("id:template-import-sheet");
  await app.press("id:template-import-submit");
  await app.waitFor("Enter the repository URL.");
  await app.type("id:template-import-url", "https://example.invalid/team/setup.git");
  await app.press("id:template-import-submit");
  await app.waitFor("id:template-card-imported-new");
  expect(commandLog(app)).toContain('"type":"import_template"');
});
