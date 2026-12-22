import { expect, open, test } from "nsh/test";
import { appTexts } from "../../questions/question-test-texts";
import { commandLog } from "../../tooling/tooling-test-log";

async function openScreen(entry: string) {
  const app = await open(entry, { platform: "macos", width: 1100, height: 900 });
  await app.waitFor("id:integrations-screen");
  return app;
}

const hasText = (app: { texts: () => unknown[] }, part: string): boolean =>
  appTexts(app).some((text) => text.includes(part));

test("not connected: both cards offer a connect form and no project block", async () => {
  const app = await openScreen("./harness-not-connected.tsx");
  await app.waitFor("id:integrations-form-github");
  expect(app.shows("id:integrations-form-gitlab")).toBe(true);
  expect(app.shows("id:integrations-api-base")).toBe(true);
  expect(app.shows("id:integrations-options")).toBe(false);
  expect(hasText(app, "Not connected")).toBe(true);
});

test("connect sends set_forge and then shows the connected card", async () => {
  const app = await openScreen("./harness-not-connected.tsx");
  await app.waitFor("id:integrations-secret-github");
  await app.press("id:integrations-secret-github");
  await app.press("id:integrations-secret-github-option-bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbb10");
  await app.press("id:integrations-connect-github");
  await app.waitFor("id:integrations-summary-github");
  expect(commandLog(app)).toContain('"type":"set_forge"');
  expect(commandLog(app)).toContain('"token":"bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbb10"');
  expect(app.shows("id:integrations-options")).toBe(true);
  expect(hasText(app, "from Secrets · repo, workflow")).toBe(true);
});

test("a rejected connection shows the daemon's message and stays unconnected", async () => {
  const app = await openScreen("./harness-reject.tsx");
  await app.waitFor("id:integrations-secret-github");
  await app.press("id:integrations-secret-github");
  await app.press("id:integrations-secret-github-option-bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbb10");
  await app.press("id:integrations-connect-github");
  await app.waitFor("id:integrations-error-github");
  expect(hasText(app, "token rejected: bad credentials")).toBe(true);
  expect(app.shows("id:integrations-summary-github")).toBe(false);
});

test("without secrets the card points to the Secrets screen", async () => {
  const app = await openScreen("./harness-no-secrets.tsx");
  await app.waitFor("id:integrations-no-secrets-github");
  expect(app.shows("id:integrations-new-secret-github")).toBe(true);
  expect(app.shows("id:integrations-secret-github")).toBe(false);
});

test("connecting disables the button and says so", async () => {
  const app = await open("./harness-connecting.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:integrations-connect-gitlab");
  expect(hasText(app, "Connecting…")).toBe(true);
});

test("connected: account, token name, scopes and the project block", async () => {
  const app = await openScreen("./harness-connected.tsx");
  await app.waitFor("id:integrations-summary-github");
  expect(hasText(app, "acme")).toBe(true);
  expect(hasText(app, "from Secrets · repo, workflow")).toBe(true);
  expect(app.shows("id:integrations-scopes-github")).toBe(false);
  expect(app.shows("id:integrations-slug-backend")).toBe(true);
  expect(app.shows("id:integrations-pr-42")).toBe(true);
  expect(hasText(app, "CI passing")).toBe(true);
  expect(hasText(app, "CI failed · fix task Fix: money rounding")).toBe(true);
  expect(hasText(app, "Merged")).toBe(true);
});

test("wrong scopes show the warning banner", async () => {
  const app = await openScreen("./harness-wrong-scopes.tsx");
  await app.waitFor("id:integrations-scopes-github");
  expect(hasText(app, 'lacks the "repo" scope')).toBe(true);
});

test("each switch sends set_forge with its flag turned off", async () => {
  const app = await openScreen("./harness-connected.tsx");
  await app.waitFor("id:integrations-options");
  for (const key of [
    "pr_on_approve",
    "comments_to_fix_tasks",
    "require_ci_green",
    "delete_branch_after_merge",
  ]) {
    await app.press(`id:integrations-toggle-${key}`);
    await app.waitUntil(() => commandLog(app).includes(`"${key}":false`));
  }
});

test("import switch clears the label and sets it back", async () => {
  const app = await openScreen("./harness-connected.tsx");
  await app.waitFor("id:integrations-import-switch");
  await app.press("id:integrations-import-switch");
  await app.waitUntil(() => !commandLog(app).includes('"import_label"'));
  await app.press("id:integrations-import-switch");
  await app.waitUntil(() => commandLog(app).includes('"import_label":"kas"'));
});

test("repository override is saved and can go back to the remote", async () => {
  const app = await openScreen("./harness-connected.tsx");
  await app.waitFor("id:integrations-edit-backend");
  await app.press("id:integrations-edit-backend");
  await app.type("id:integrations-slug-input-backend", "-fork");
  await app.press("id:integrations-slug-save-backend");
  await app.waitFor("id:integrations-override-backend");
  expect(commandLog(app)).toContain("acme/shop-api-backend-fork");
  await app.press("id:integrations-edit-backend");
  await app.press("id:integrations-slug-clear-backend");
  await app.waitUntil(() => !app.shows("id:integrations-override-backend"));
});

test("disconnect sends disconnect_forge and drops the project block", async () => {
  const app = await openScreen("./harness-connected.tsx");
  await app.waitFor("id:integrations-disconnect-github");
  await app.press("id:integrations-disconnect-github");
  await app.waitUntil(() => commandLog(app).includes('"type":"disconnect_forge"'));
  await app.waitUntil(() => !app.shows("id:integrations-options"));
});

test("a forge_changed event updates the PR list in place", async () => {
  const app = await openScreen("./harness-connected.tsx");
  await app.waitFor("id:integrations-pr-38");
  await app.press("id:integrations-harness-ci");
  await app.waitUntil(
    () => !hasText(app, "CI failed · fix task Fix: money rounding"),
  );
  await app.press("id:integrations-harness-block");
  await app.waitUntil(() => hasText(app, "Blocked · review required"));
});
