/**
 * Import sheet and export sheet on the Rules screen.
 */
import { expect, open, test } from "nsh/test";
import { IMPORT_PATHS } from "./tests/rules-import-sample";

function joined(app: { texts: () => readonly unknown[] }): string {
  return app
    .texts()
    .map((item) => String(item))
    .join("\n");
}

const SIZE = { platform: "macos" as const, width: 1440, height: 900 };

test("import tabs list only formats that exist", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-import-open");
  await app.press("id:rules-import-open");
  await app.waitFor("id:rules-import-tabs");
  expect(app.shows("id:rules-import-tabs-agents_md")).toBe(true);
  expect(app.shows("id:rules-import-tabs-claude_md")).toBe(true);
  expect(app.shows("id:rules-import-tabs-cursor_mdc")).toBe(true);
  expect(joined(app)).toContain(`${IMPORT_PATHS.agents} · 61 lines`);
  await app.press("id:rules-import-tabs-claude_md");
  await app.waitUntil(() =>
    joined(app).includes(`${IMPORT_PATHS.claude} · 24 lines`),
  );
  expect(joined(app)).toContain(
    "Frontend uses only primitives from app/src/ui/",
  );
});

test("import empty sources shows the empty state", async () => {
  const app = await open("./tests/test-rules-no-sources.tsx", SIZE);
  await app.waitFor("id:rules-import-open");
  await app.press("id:rules-import-open");
  await app.waitFor("id:rules-import-empty");
  expect(joined(app)).toContain("No import sources");
  expect(joined(app)).toContain(
    "Add an AGENTS.md, CLAUDE.md or .cursor/rules/*.mdc to the repo to import its rules.",
  );
  expect(app.shows("id:rules-import-submit")).toBe(false);
  expect(app.shows("id:rules-import-cancel")).toBe(true);
});

test("duplicate candidates start unchecked and count as skipped", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-import-open");
  await app.press("id:rules-import-open");
  await app.waitFor("id:rules-import-list");
  expect(joined(app)).toContain("Possible duplicate of");
  expect(joined(app)).toContain("3 of 4 selected · 1 duplicate skipped");
});

test("select none and select all update the import footer", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-import-open");
  await app.press("id:rules-import-open");
  await app.waitFor("id:rules-import-none");
  await app.press("id:rules-import-none");
  await app.waitUntil(() =>
    joined(app).includes("0 of 4 selected · 1 duplicate skipped"),
  );
  await app.press("id:rules-import-all");
  await app.waitUntil(() =>
    joined(app).includes("4 of 4 selected · 0 duplicates skipped"),
  );
});

test("import selected sends reasons and closes the sheet", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-import-open");
  await app.press("id:rules-import-open");
  await app.waitFor("id:rules-import-submit");
  await app.press("id:rules-import-submit");
  await app.waitUntil(() => joined(app).includes('"type":"import_rules"'));
  expect(joined(app)).toContain(
    `"reason":"Imported from ${IMPORT_PATHS.agents}:8"`,
  );
  expect(joined(app)).not.toContain(
    `"reason":"Imported from ${IMPORT_PATHS.agents}:14"`,
  );
  await app.waitFor("id:rules-toast");
  expect(joined(app)).toContain("3 rules imported");
  expect(app.shows("id:rules-import")).toBe(false);
  await app.waitFor("Edit only the paths your role owns");
});

test("import validation error stays inline in the sheet", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-import-open");
  await app.press("id:rules-fail-import");
  await app.press("id:rules-import-open");
  await app.waitFor("id:rules-import-submit");
  await app.press("id:rules-import-submit");
  await app.waitFor("id:rules-import-error");
  expect(joined(app)).toContain("Title is required.");
  expect(app.shows("id:rules-import")).toBe(true);
  expect(app.shows("id:rules-toast")).toBe(false);
});

test("export lists files and Copy writes the preview", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-export-open");
  await app.press("id:rules-export-open");
  await app.waitFor("id:rules-export");
  expect(joined(app)).toContain("Nothing is written to your repo.");
  await app.waitFor("AGENTS.md");
  expect(joined(app)).toContain("# Project rules");
  await app.press("id:rules-export-copy-AGENTS.md");
  await app.waitFor("Copied");
  await app.waitUntil(() =>
    joined(app).includes("# Project rules"),
  );
  expect(joined(app)).toContain("Squash-merge task branches into main");
});
