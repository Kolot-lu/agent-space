import { expect, test, type App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const OLD = "id:needs-you-question-q-old";
const NEW = "id:needs-you-question-q-new";

async function openList(): Promise<App> {
  const app = await openHarness("./tests/test-needs-you.tsx");
  await app.waitFor(NEW);
  return app;
}

/** Opens the answer dialog from a card. */
async function answer(app: App, id: string): Promise<void> {
  await app.press(`id:needs-you-answer-${id}`);
  await app.waitFor("id:question-dialog");
}

async function send(app: App): Promise<void> {
  await app.press("id:question-answer-send");
  await app.waitFor("id:question-dialog", { state: "gone" });
}

test("one list and count: the request first, then questions for the user, oldest first", async () => {
  const app = await openList();
  const texts = screenTexts(app);
  expect(texts).toContain("NEEDS YOU · 6");
  expect(texts.indexOf("Which regions?")).toBeLessThan(texts.indexOf("Which colour?"));
  expect(texts.join("\n").indexOf("Run cargo test")).toBeLessThan(
    texts.join("\n").indexOf("Which regions?"),
  );
  expect(texts).toContain("backend, frontend ask");
  expect(texts).toContain("5 min");
  expect(texts).toContain("3 h");
  expect(texts).not.toContain("Matches the logo");
  expect(texts).not.toContain("Not for the user");
});

test("an option is only selected until Send, one at a time", async () => {
  const app = await openList();
  await answer(app, "q-new");
  expect(screenTexts(app)).toContain("Matches the logo");
  await app.press("id:question-option-0-0");
  await app.press("id:question-option-0-1");
  expect(screenTexts(app)).toContain("sent:");
  await send(app);
  await app.waitFor(NEW, { state: "gone" });
  expect(screenTexts(app)).toContain("sent:q-new||1");
});

test("several options and the user's own words are sent together", async () => {
  const app = await openList();
  await answer(app, "q-old");
  await app.press("id:question-option-0-0");
  await app.press("id:question-option-0-1");
  await app.type("id:question-answer-input-0", "Europe first");
  await send(app);
  await app.waitFor(OLD, { state: "gone" });
  expect(screenTexts(app)).toContain("sent:q-old|Europe first|0+1");
});

test("a half-written answer stays when the list changes", async () => {
  const app = await openList();
  await answer(app, "q-old");
  await app.type("id:question-answer-input-0", "Not sure yet");
  await app.keyboard.press("escape");
  await app.waitFor("id:question-dialog", { state: "gone" });
  await app.press("id:needs-harness-add");
  await app.waitFor("id:needs-you-question-q-added");
  await answer(app, "q-old");
  expect(app.value("id:question-answer-input-0")).toBe("Not sure yet");
});

test("the questions of one call keep the order they were asked in", async () => {
  const app = await openList();
  expect(screenTexts(app)).toContain("2 questions");
  await answer(app, "q-first");
  const texts = screenTexts(app);
  expect(texts.lastIndexOf("First of one call?")).toBeLessThan(
    texts.indexOf("Second of one call?"),
  );
});

test("a question without the new fields is answered in the user's own words", async () => {
  const app = await openList();
  await answer(app, "q-plain");
  expect(app.shows("id:question-option-0-0")).toBe(false);
  await app.type("id:question-answer-input-0", "Yes, keep it");
  await send(app);
  await app.waitFor("id:needs-you-question-q-plain", { state: "gone" });
  expect(screenTexts(app)).toContain("sent:q-plain|Yes, keep it|");
});

test("Dismiss withdraws the question without answering it", async () => {
  const app = await openList();
  await app.press("id:needs-you-dismiss-q-new");
  await app.waitFor(NEW, { state: "gone" });
  expect(screenTexts(app)).toContain("sent:dismissed:q-new");
  expect(screenTexts(app)).toContain("NEEDS YOU · 5");
});

test("a notification pressed after a click in the history wins", async () => {
  const app = await openHarness("./tests/test-feed-highlight.tsx", { width: 1100, height: 800 });
  await app.waitFor("id:needs-you-list");
  await app.press("text:An older question");
  expect(app.shows("id:needs-you-highlighted")).toBe(false);
  await app.press("id:highlight-notify");
  await app.waitFor("id:needs-you-highlighted");
});

test("a dismissed question leaves no draft behind", async () => {
  const app = await openList();
  await answer(app, "q-new");
  await app.type("id:question-answer-input-0", "never sent");
  await app.press("id:question-dialog-dismiss");
  await app.waitFor(NEW, { state: "gone" });
  await app.press("id:needs-harness-restore");
  await app.waitFor(NEW);
  await answer(app, "q-new");
  expect(app.value("id:question-answer-input-0")).toBe("");
});
