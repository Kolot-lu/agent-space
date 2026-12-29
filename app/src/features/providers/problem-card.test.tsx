import { expect, open, test } from "nsh/test";

const WINDOW = { platform: "macos", width: 1600, height: 1100 } as const;

function texts(app: { texts: () => unknown[] }): string[] {
  return app.texts().map((item) => String(item));
}

function pressedOf(app: { texts: () => unknown[] }): string {
  const row = texts(app).find((text) => text.includes(":"));
  return row ?? "";
}

test("a program KAS manages is offered Reinstall, whatever the provider", async () => {
  const app = await open("./problem-card-harness.tsx", WINDOW);
  await app.waitFor("id:claude-reinstall-fix");
  for (const id of ["claude-reinstall", "cursor-reinstall"]) {
    expect(app.shows(`id:${id}-fix`)).toBe(true);
    // Reinstall is the primary button, so it is not offered twice.
    expect(app.shows(`id:${id}-reinstall`)).toBe(false);
    expect(app.shows(`id:${id}-remove`)).toBe(true);
  }
  await app.press("id:claude-reinstall-fix");
  await app.press("id:cursor-reinstall-fix");
  await app.waitUntil(() => pressedOf(app).includes("cursor-reinstall:reinstall"));
  expect(pressedOf(app)).toContain("claude-reinstall:reinstall");
  expect(pressedOf(app)).not.toContain("sign_in");
});

test("a program the user installed is offered a KAS copy, never a Remove", async () => {
  const app = await open("./problem-card-harness.tsx", WINDOW);
  await app.waitFor("id:claude-copy-fix");
  for (const id of ["claude-copy", "cursor-copy"]) {
    expect(app.shows(`id:${id}-remove`)).toBe(false);
  }
  await app.press("id:claude-copy-fix");
  await app.press("id:cursor-copy-fix");
  await app.waitUntil(() => pressedOf(app).includes("cursor-copy:install"));
  expect(pressedOf(app)).toContain("claude-copy:install");
});

test("another copy that was found is offered first", async () => {
  const app = await open("./problem-card-harness.tsx", WINDOW);
  await app.waitFor("id:claude-use-fix");
  expect(texts(app).some((text) => text.includes("Use /usr/local/bin/claude"))).toBe(true);
  await app.press("id:claude-use-fix");
  await app.waitUntil(() => pressedOf(app).includes("claude-use:use /usr/local/bin/claude"));
  expect(app.shows("id:claude-use-install-copy")).toBe(true);
});

test("a sign-in problem offers Sign in again and keeps the other actions", async () => {
  const app = await open("./problem-card-harness.tsx", WINDOW);
  await app.waitFor("id:cursor-sign-fix");
  expect(texts(app).some((text) => text.includes("Sign-in expired"))).toBe(true);
  expect(app.shows("id:cursor-sign-update")).toBe(true);
  expect(app.shows("id:cursor-sign-reinstall")).toBe(true);
  expect(app.shows("id:cursor-sign-remove")).toBe(true);
  await app.press("id:cursor-sign-fix");
  await app.waitUntil(() => pressedOf(app).includes("cursor-sign:sign_in"));
});

test("a failed install says so and tries again; an unknown problem has no guess", async () => {
  const app = await open("./problem-card-harness.tsx", WINDOW);
  await app.waitFor("id:claude-failed-fix");
  expect(texts(app).some((text) => text.includes("Install failed"))).toBe(true);
  await app.press("id:claude-failed-fix");
  await app.waitUntil(() => pressedOf(app).includes("claude-failed:install"));
  expect(app.shows("id:cursor-other-fix")).toBe(false);
  expect(app.shows("id:cursor-other-install-copy")).toBe(true);
});

test("Reinstall asks first, then runs", async () => {
  const app = await open("./problem-card-harness.tsx", WINDOW);
  await app.waitFor("id:cursor-sign-reinstall");
  await app.press("id:cursor-sign-reinstall");
  await app.waitFor("id:cursor-sign-confirm-yes");
  expect(pressedOf(app)).not.toContain("cursor-sign:reinstall");
  await app.press("id:cursor-sign-confirm-yes");
  await app.waitUntil(() => pressedOf(app).includes("cursor-sign:reinstall"));
});

const PAGES = [
  { harness: "./problem-screen-harness.tsx", claude: "provider-card-claude", cursor: "provider-card-cursor" },
  { harness: "./problem-settings-harness.tsx", claude: "settings-provider-claude", cursor: "settings-provider-cursor" },
] as const;

test("both pages show the same repair for a missing or broken program", async () => {
  for (const page of PAGES) {
    const app = await open(page.harness, { platform: "macos", width: 1400, height: 1400 });
    await app.waitFor(`id:${page.claude}-fix`);
    expect(texts(app).some((text) => text === "Reinstall")).toBe(true);
    expect(app.shows(`id:${page.claude}-remove`)).toBe(true);
    expect(texts(app).some((text) => text === "Install a KAS copy")).toBe(true);
    expect(app.shows(`id:${page.cursor}-fix`)).toBe(true);
    expect(app.shows(`id:${page.cursor}-remove`)).toBe(false);
  }
});
