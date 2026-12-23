import { expect, test, type App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const ENTRY = "./tests/test-composer-suggest.tsx";

function draft(app: App): string {
  const line = screenTexts(app).find((t) => t.startsWith("draft:"));
  return line?.slice("draft:".length) ?? "";
}

async function opened(): Promise<App> {
  const app = await openHarness(ENTRY, { width: 720, height: 560 });
  await app.waitFor("id:shot-composer");
  return app;
}

test("toolbar shows provider, model, effort and permission mode", async () => {
  const app = await opened();
  await app.waitFor("id:composer-model");
  await app.waitFor("id:composer-effort");
  await app.waitFor("id:composer-permission-mode");
  const texts = screenTexts(app);
  expect(texts.some((t) => t.includes("high"))).toBe(true);
  expect(texts.some((t) => t.includes("Ask me"))).toBe(true);
});

test("permission chip opens a list and picks a mode", async () => {
  const app = await opened();
  await app.press("id:composer-permission-mode");
  await app.waitFor("id:composer-permission-mode-option-auto");
  await app.press("id:composer-permission-mode-option-auto");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("Full auto")));
});

test("@ lists agents and files and a pick inserts the name", async () => {
  const app = await opened();
  await app.type("id:shot-composer", "Ask @fr");
  await app.waitFor("id:shot-composer-suggestions");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t.includes("i18n/fr.json")),
  );
  expect(screenTexts(app).some((t) => t.includes("Agents"))).toBe(true);
  await app.keyboard.press("enter");
  await app.waitUntil(() => draft(app).includes("@frontend"));
  expect(draft(app)).toContain("Ask @frontend");
});

test("arrow keys move the highlight and Enter inserts a file path", async () => {
  const app = await opened();
  await app.type("id:shot-composer", "@fr");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t.includes("i18n/fr.json")),
  );
  // agents first (frontend), then files in daemon order (FreeShipping, i18n/fr.json)
  await app.keyboard.press("down");
  await app.keyboard.press("down");
  await app.keyboard.press("enter");
  await app.waitUntil(() => draft(app).includes("src/i18n/fr.json"));
});

test("/ lists skills and Escape closes the list", async () => {
  const app = await opened();
  await app.type("id:shot-composer", "/");
  await app.waitFor("id:shot-composer-suggestions");
  expect(screenTexts(app).some((t) => t.includes("Where the project stands"))).toBe(true);
  await app.keyboard.press("escape");
  await app.waitUntil(() => !screenTexts(app).some((t) => t.includes("Where the project stands")));
});

test("typing @ with no match leaves Enter to send/newline, not the list", async () => {
  const app = await opened();
  await app.type("id:shot-composer", "hi @zzzz");
  await app.waitUntil(() => draft(app).includes("zzzz"));
  expect(screenTexts(app).some((t) => t.includes("to move · Enter"))).toBe(false);
});

test("a picked path with underscores is inserted as code, unescaped", async () => {
  const app = await opened();
  await app.type("id:shot-composer", "@my_f");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("my_file_v2.ts")));
  await app.keyboard.press("enter");
  await app.waitUntil(() => draft(app).includes("my_file_v2.ts"));
  expect(draft(app)).toContain("`@src/api/my_file_v2.ts`");
});
