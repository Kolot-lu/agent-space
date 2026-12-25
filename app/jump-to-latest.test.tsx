import process from "process";
import { expect, open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const OPTIONS = { platform: "macos", width: 720, height: 600 } as const;

test("jump button is hidden at the bottom, shows after scrolling up, click returns", async () => {
  const app = await open("./tests/test-jump-to-latest.tsx", OPTIONS);
  await app.waitFor("id:jump-log");
  await app.waitUntil(() =>
    app.texts().map(String).some((t) => t.includes("Answer 12")),
  );
  expect(app.shows("id:jump-log-jump")).toBe(false);

  await app.scroll("id:jump-log", -1500);
  await app.waitFor("id:jump-log-jump");
  expect(app.shows("id:jump-log-jump")).toBe(true);

  await app.press("id:jump-log-jump");
  await app.waitUntil(() => !app.shows("id:jump-log-jump"));
  await app.waitUntil(() =>
    app.texts().map(String).some((t) => t.includes("Answer 12")),
  );
  expect(app.shows("id:jump-log-jump")).toBe(false);
});

test("jump button hides when the user scrolls back to the bottom", async () => {
  const app = await open("./tests/test-jump-to-latest.tsx", OPTIONS);
  await app.waitFor("id:jump-log");
  await app.waitUntil(() =>
    app.texts().map(String).some((t) => t.includes("Answer 12")),
  );
  await app.scroll("id:jump-log", -1500);
  await app.waitFor("id:jump-log-jump");
  await app.scroll("id:jump-log", 5000);
  await app.waitUntil(() => !app.shows("id:jump-log-jump"));
  expect(app.shows("id:jump-log-jump")).toBe(false);
});

test("screenshots of user message spacing and the jump button", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }
  for (const scheme of ["light", "dark"] as const) {
    const app = await open("./tests/test-jump-to-latest.tsx", {
      ...OPTIONS,
      colorScheme: scheme,
    });
    await app.waitFor("id:jump-log");
    await app.waitUntil(() =>
      app.texts().map(String).some((t) => t.includes("Answer 12")),
    );
    await app.screenshot(`${SCREENSHOT_DIR}/feed-user-spacing-${scheme}.png`);
    await app.scroll("id:jump-log", -700);
    await app.waitFor("id:jump-log-jump");
    await app.screenshot(`${SCREENSHOT_DIR}/jump-to-latest-${scheme}.png`);
  }
});
