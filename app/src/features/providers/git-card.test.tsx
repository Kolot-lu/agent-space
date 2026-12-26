import { expect, open, test } from "nsh/test";

const WINDOW = { platform: "macos", width: 1100, height: 800 } as const;

function texts(app: { texts: () => unknown[] }): string[] {
  return app.texts().map((item) => String(item));
}

test("every state shows its pill and actions", async () => {
  const app = await open("./git-card-harness-states.tsx", WINDOW);
  await app.waitFor("id:git-mac-install");
  expect(app.shows("id:git-linux-command")).toBe(true);
  expect(texts(app).some((text) => text.includes("sudo apt install git"))).toBe(true);
  expect(app.shows("id:git-linux-check")).toBe(true);
  expect(app.shows("id:git-identity-identity-save")).toBe(true);
  expect(app.shows("id:git-ready-edit")).toBe(true);
  expect(texts(app).some((text) => text.includes("ana@example.com"))).toBe(true);
  expect(app.shows("id:git-optional-skip")).toBe(true);
  expect(app.shows("id:git-mac-skip")).toBe(false);
});

test("Save names the empty name and the bad email without calling the daemon", async () => {
  const app = await open("./git-card-harness-form.tsx", WINDOW);
  await app.waitFor("id:git-card-identity-save");
  await app.type("id:git-card-identity-email", "nope");
  await app.press("id:git-card-identity-save");
  await app.waitFor("id:git-card-identity-name-error");
  expect(app.shows("id:git-card-identity-email-error")).toBe(true);
  expect(texts(app).some((text) => text.includes("Enter your name"))).toBe(true);
});

test("a valid identity clears the field errors", async () => {
  const app = await open("./git-card-harness-form.tsx", WINDOW);
  await app.waitFor("id:git-card-identity-save");
  await app.press("id:git-card-identity-save");
  await app.waitFor("id:git-card-identity-name-error");
  await app.type("id:git-card-identity-name", "Ana Lopez");
  await app.type("id:git-card-identity-email", "ana@example.com");
  await app.press("id:git-card-identity-save");
  // No daemon behind the harness: validation passes, so the errors disappear.
  await app.waitUntil(() => !app.shows("id:git-card-identity-name-error"));
  expect(app.shows("id:git-card-identity-email-error")).toBe(false);
});
