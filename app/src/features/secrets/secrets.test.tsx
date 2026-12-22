import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import { commandLog } from "../tooling/tooling-test-log";

async function openSecrets(entry: string) {
  const app = await open(entry, {
    platform: "macos",
    width: 1280,
    height: 1000,
  });
  await app.waitFor("id:secrets-screen");
  return app;
}

test("secrets list groups rows and shows the callout", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-row-DATABASE_URL");
  expect(app.shows("id:secrets-callout")).toBe(true);
  expect(app.shows("id:secrets-row-STRIPE_KEY")).toBe(true);
  expect(app.shows("id:secrets-row-NEXT_PUBLIC_API_URL")).toBe(true);
  expect(app.shows("id:secrets-request-STRIPE_KEY")).toBe(true);
});

test("empty secrets shows the empty state", async () => {
  const app = await openSecrets("./shop-harness-secrets-empty.tsx");
  await app.waitFor("id:secrets-empty");
});

test("secrets load error is shown", async () => {
  const app = await openSecrets("./shop-harness-secrets-error.tsx");
  await app.waitFor("id:secrets-error");
});

test("reveal asks the daemon and shows the value", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-reveal-DATABASE_URL");
  await app.press("id:secrets-reveal-DATABASE_URL");
  await app.waitFor("id:secrets-value-DATABASE_URL");
  expect(commandLog(app)).toContain('"type":"reveal_secret"');
});

test("revealed value offers copy and hide", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-reveal-DATABASE_URL");
  await app.press("id:secrets-reveal-DATABASE_URL");
  await app.waitFor("id:secrets-hide-DATABASE_URL");
  expect(app.shows("id:secrets-copy-DATABASE_URL")).toBe(true);
  await app.press("id:secrets-hide-DATABASE_URL");
  await app.waitFor("id:secrets-reveal-DATABASE_URL");
});

test("reveal error is shown when OS authentication fails", async () => {
  const app = await openSecrets("./shop-harness-secrets-reveal-error.tsx");
  await app.waitFor("id:secrets-reveal-DATABASE_URL");
  await app.press("id:secrets-reveal-DATABASE_URL");
  await app.waitFor("id:secrets-action-error");
});

test("import sheet lists discovered files and imports keys", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-import-open");
  await app.press("id:secrets-import-open");
  await app.waitFor("id:secrets-import");
  expect(app.shows("id:secrets-import-file-.env")).toBe(true);
  await app.press("id:secrets-import-confirm");
  await app.waitUntil(() => commandLog(app).includes('"type":"import_env"'));
});

test("audit tab filters by secret", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-tabs");
  await app.press("text:Audit 3");
  await app.waitFor("id:secrets-audit");
  expect(app.shows("id:secrets-audit-row-DATABASE_URL")).toBe(true);
  await app.press("id:secrets-audit-secret");
  await app.press("id:secrets-audit-secret-option-STRIPE_KEY");
  await app.waitUntil(() => !app.shows("id:secrets-audit-row-DATABASE_URL"));
  expect(app.shows("id:secrets-audit-row-STRIPE_KEY")).toBe(true);
});

test("audit tab filters by agent", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-tabs");
  await app.press("text:Audit 3");
  await app.waitFor("id:secrets-audit");
  await app.press("id:secrets-audit-agent");
  await app.press("id:secrets-audit-agent-option-frontend");
  await app.waitUntil(() => !app.shows("id:secrets-audit-row-DATABASE_URL"));
  expect(app.shows("id:secrets-audit-row-NEXT_PUBLIC_API_URL")).toBe(true);
});

test("allow once calls allow_secret_once", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-allow-once-STRIPE_KEY");
  await app.press("id:secrets-allow-once-STRIPE_KEY");
  await app.waitUntil(() =>
    commandLog(app).includes('"type":"allow_secret_once"'),
  );
});

test("deny calls deny_secret_grant", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-deny-STRIPE_KEY");
  await app.press("id:secrets-deny-STRIPE_KEY");
  await app.waitUntil(() =>
    commandLog(app).includes('"type":"deny_secret_grant"'),
  );
});

test("grant to role approves the changeset", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-grant-role-STRIPE_KEY");
  await app.press("id:secrets-grant-role-STRIPE_KEY");
  await app.waitUntil(() => commandLog(app).includes('"type":"approve_change"'));
});

test("rotate offers to restart running commands", async () => {
  const app = await openSecrets("./shop-harness-secrets-rotate.tsx");
  await app.waitFor("id:secrets-rotate-DATABASE_URL");
  await app.press("id:secrets-rotate-DATABASE_URL");
  await app.waitFor("id:secrets-editor-value");
  await app.type("id:secrets-editor-value", "rotated-value");
  await app.press("id:secrets-editor-save");
  await app.waitFor("id:secrets-restart-dialog");
  await app.press("id:secrets-restart-confirm");
  await app.waitUntil(() =>
    commandLog(app).includes('"type":"restart_commands"'),
  );
});

test("add secret calls create_secret", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-add");
  await app.press("id:secrets-add");
  await app.waitFor("id:secrets-editor-name");
  await app.type("id:secrets-editor-name", "REDIS_URL");
  await app.type("id:secrets-editor-value", "redis://localhost");
  await app.press("id:secrets-editor-save");
  await app.waitUntil(() => commandLog(app).includes('"type":"create_secret"'));
});

test("delete asks to confirm", async () => {
  const app = await openSecrets("./shop-harness-secrets.tsx");
  await app.waitFor("id:secrets-delete-DATABASE_URL");
  await app.press("id:secrets-delete-DATABASE_URL");
  await app.waitFor("id:secrets-delete-dialog");
  await app.press("id:secrets-delete-confirm");
  await app.waitUntil(() => commandLog(app).includes('"type":"delete_secret"'));
});
