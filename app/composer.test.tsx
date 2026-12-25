import { expect, test, type App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";
import { LONG_PASTE_MIN_LINES } from "./src/ui/composer/paste";

function draftText(app: App): string {
  const line = screenTexts(app).find((t) => t.startsWith("draft:"));
  return line?.slice("draft:".length) ?? "";
}

function sentText(app: App): string {
  const line = screenTexts(app).find((t) => t.startsWith("sent:"));
  return line?.slice("sent:".length) ?? "";
}

test("composer Markdown value updates and Send clears after send", async () => {
  const app = await openHarness("./tests/test-composer.tsx");
  await app.waitFor("id:harness-composer");
  await app.type("id:harness-composer", "hello **world**");
  await app.waitUntil(() => draftText(app).includes("hello"));
  await app.press("id:harness-send");
  await app.waitUntil(() => sentText(app).includes("hello"));
  expect(sentText(app).includes("hello")).toBe(true);
  expect(draftText(app).trim()).toBe("");
});

test("composer Stop shows while working and calls onStop", async () => {
  const app = await openHarness("./tests/test-composer.tsx");
  await app.waitFor("id:harness-composer");
  await app.press("id:harness-set-working");
  await app.waitFor("id:harness-stop");
  await app.waitUntil(() =>
    screenTexts(app).some((t) =>
      t.includes("coordinator is working · Enter sends now or queues · Esc or Stop to interrupt"),
    ),
  );
  await app.press("id:harness-stop");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t === "stopped:yes"),
  );
});

test("composer Escape while focused and working calls onStop", async () => {
  const app = await openHarness("./tests/test-composer.tsx");
  await app.waitFor("id:harness-composer");
  await app.press("id:harness-set-working");
  await app.waitFor("id:harness-stop");
  await app.type("id:harness-composer", "still typing");
  await app.keyboard.press("escape");
  await app.waitUntil(() =>
    screenTexts(app).some((t) => t === "stopped:yes"),
  );
});

test("composer code paste becomes a fenced block with plain-text undo", async () => {
  const app = await openHarness("./tests/test-composer.tsx");
  await app.waitFor("id:harness-composer");
  await app.press("id:harness-smart-code");
  await app.waitFor("id:harness-composer-code-paste-note");
  await app.waitUntil(() => draftText(app).includes("println"));
  expect(draftText(app).includes("```")).toBe(true);
  await app.press("id:harness-composer-paste-plain");
  await app.waitUntil(() => {
    const draft = draftText(app);
    return draft.includes("println") && !draft.includes("```");
  });
});

test("composer long paste shows chip and keeps full text in the value", async () => {
  const app = await openHarness("./tests/test-composer.tsx");
  await app.waitFor("id:harness-composer");
  await app.press("id:harness-smart-long");
  await app.waitUntil(() =>
    screenTexts(app).some((t) =>
      t.includes(`Pasted ${LONG_PASTE_MIN_LINES} lines`),
    ),
  );
  const draft = draftText(app);
  expect(draft.includes("log line 0")).toBe(true);
  expect(draft.includes(`log line ${LONG_PASTE_MIN_LINES - 1}`)).toBe(true);
  expect(draft.includes("```")).toBe(true);
});

test("composer Enter sends via keyboard", async () => {
  const app = await openHarness("./tests/test-composer.tsx");
  await app.waitFor("id:harness-composer");
  await app.type("id:harness-composer", "ping");
  await app.waitUntil(() => draftText(app).includes("ping"));
  await app.keyboard.press("Enter");
  await app.waitUntil(() => sentText(app).includes("ping"));
});

test("composer keeps Send next to Stop while the agent works", async () => {
  const app = await openHarness("./tests/test-composer.tsx");
  await app.waitFor("id:harness-composer");
  await app.press("id:harness-set-working");
  await app.waitFor("id:harness-stop");
  await app.type("id:harness-composer", "while busy");
  await app.waitUntil(() => draftText(app).includes("while busy"));
  expect(app.shows("id:harness-send")).toBe(true);
  await app.keyboard.press("Enter");
  await app.waitUntil(() => sentText(app).includes("while busy"));
  expect(app.shows("id:harness-stop")).toBe(true);
});
