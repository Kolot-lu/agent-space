/**
 * Edit-checks sheet, inspector enforcement rows, retired state and proposal source.
 */
import { expect, open, test } from "nsh/test";
import { RULE_IDS } from "./tests/rules-sample";

function joined(app: { texts: () => readonly unknown[] }): string {
  return app
    .texts()
    .map((item) => String(item))
    .join("\n");
}

const SIZE = { platform: "macos" as const, width: 1440, height: 900 };

async function openInspector(title: string) {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor(title);
  await app.press(title);
  await app.waitFor("id:rules-inspector-title");
  return app;
}

test("inspector lists checks with kind labels", async () => {
  const app = await openInspector(
    "Use thiserror in libraries, anyhow only in the daemon",
  );
  await app.waitFor("id:rules-enforced-list");
  const texts = joined(app);
  expect(texts).toContain("Lint config");
  expect(texts).toContain("clippy.toml");
  expect(texts).toContain("CI step");
  expect(texts.replaceAll("\u200b", "")).toContain(
    ".github/workflows/ci.yml#clippy",
  );
  expect(app.shows("id:rules-edit-checks")).toBe(true);
});

test("daemon checks show product names", async () => {
  const app = await openInspector(
    "Run cargo test -p <crate> before completing a task",
  );
  await app.waitFor("id:rules-enforced-list");
  expect(joined(app)).toContain("Daemon check");
  expect(joined(app)).toContain("Tests pass");
});

test("Turn into a check opens the sheet with one empty row", async () => {
  const app = await openInspector("Never log request bodies under /payments");
  await app.waitFor("id:rules-turn-into-check");
  await app.press("id:rules-turn-into-check");
  await app.waitFor("id:rules-checks-sheet");
  expect(app.shows("id:rules-check-row-0")).toBe(true);
  expect(app.shows("id:rules-check-row-1")).toBe(false);
  expect(joined(app)).toContain("Hook name (pre-commit, pre-push");
});

test("add and remove rows, cap at 10", async () => {
  const app = await openInspector(
    "Use thiserror in libraries, anyhow only in the daemon",
  );
  await app.press("id:rules-edit-checks");
  await app.waitFor("id:rules-check-row-1");
  await app.press("id:rules-checks-add");
  await app.waitFor("id:rules-check-row-2");
  await app.press("id:rules-check-remove-2");
  await app.waitUntil(() => !app.shows("id:rules-check-row-2"));
  for (let i = 0; i < 8; i += 1) {
    await app.press("id:rules-checks-add");
  }
  await app.waitFor("id:rules-check-row-9");
  expect(app.shows("id:rules-checks-cap")).toBe(true);
  expect(app.shows("id:rules-check-row-10")).toBe(false);
});

test("daemon kind shows the check picker", async () => {
  const app = await openInspector("Never log request bodies under /payments");
  await app.press("id:rules-turn-into-check");
  await app.waitFor("id:rules-check-kind-0");
  await app.press("id:rules-check-kind-0");
  await app.waitFor("id:rules-check-kind-0-option-daemon");
  await app.press("id:rules-check-kind-0-option-daemon");
  await app.waitFor("id:rules-check-daemon-0");
  expect(app.shows("id:rules-check-ref-0")).toBe(false);
  await app.press("id:rules-check-daemon-0");
  await app.waitFor("id:rules-check-daemon-0-option-tests_pass");
  expect(joined(app)).toContain("Owned paths only");
  expect(joined(app)).toContain("Tests pass");
});

test("save sends the checks payload", async () => {
  const app = await openInspector(
    "Use thiserror in libraries, anyhow only in the daemon",
  );
  await app.press("id:rules-edit-checks");
  await app.waitFor("id:rules-check-ref-0");
  await app.press("id:rules-checks-save");
  await app.waitUntil(() => joined(app).includes('"type":"set_rule_checks"'));
  expect(joined(app)).toContain('"kind":"lint_config"');
  expect(joined(app)).toContain("clippy.toml");
  await app.waitUntil(() => !app.shows("id:rules-checks-sheet"));
});

test("daemon validation error stays inline and the sheet stays open", async () => {
  const app = await openInspector("Never log request bodies under /payments");
  await app.press("id:rules-turn-into-check");
  await app.waitFor("id:rules-check-ref-0");
  await app.type("id:rules-check-ref-0", "missing.toml");
  await app.press("id:rules-checks-save");
  await app.waitFor("id:rules-checks-error");
  expect(joined(app)).toContain("no tracked file missing.toml");
  expect(app.shows("id:rules-checks-sheet")).toBe(true);
});

test("Retired rule has no Edit checks", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-select-retired");
  await app.press("id:rules-select-retired");
  await app.waitFor("Don't commit generated files");
  await app.waitFor("id:rules-enforced-list");
  expect(app.shows("id:rules-edit-checks")).toBe(false);
  expect(app.shows("id:rules-turn-into-check")).toBe(false);
});

test("Correction proposal shows the repeated-review source line", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.press("id:rules-tabs-proposed");
  await app.waitFor(`id:rules-proposed-source-${RULE_IDS.proposedHandlers}`);
  expect(joined(app)).toContain("From repeated review comments");
  expect(joined(app)).toContain("by System");
  expect(joined(app)).toContain("Coordinator");
});

test("Escape closes the checks sheet and Enter on the last input saves", async () => {
  const app = await openInspector("Never log request bodies under /payments");
  await app.press("id:rules-turn-into-check");
  await app.waitFor("id:rules-checks-sheet");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:rules-checks-sheet"));
  await app.press("id:rules-turn-into-check");
  await app.waitFor("id:rules-check-ref-0");
  await app.type("id:rules-check-ref-0", "pre-commit");
  await app.keyboard.press("enter");
  await app.waitUntil(() => joined(app).includes('"type":"set_rule_checks"'));
});
