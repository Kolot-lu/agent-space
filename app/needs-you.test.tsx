import { expect, test, type App } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

const OLD = "id:needs-you-question-q-old";
const NEW = "id:needs-you-question-q-new";

async function openList(): Promise<App> {
  const app = await openHarness("./tests/test-needs-you.tsx");
  await app.waitFor(NEW);
  return app;
}

test("one list and count: the request first, then questions for the user, oldest first", async () => {
  const app = await openList();
  const texts = screenTexts(app);
  expect(texts).toContain("NEEDS YOU · 6");
  expect(texts.indexOf("Which regions?")).toBeLessThan(texts.indexOf("Which colour?"));
  expect(texts.join("\n").indexOf("Run cargo test")).toBeLessThan(
    texts.join("\n").indexOf("Which regions?"),
  );
  expect(texts).toContain("backend, frontend asks");
  expect(texts).toContain("5 min");
  expect(texts).toContain("3 h");
  expect(texts).toContain("Matches the logo");
  expect(texts).not.toContain("Not for the user");
});

test("an option answers a single-choice question at once", async () => {
  const app = await openList();
  await app.press(`${NEW} >> id:question-option-1`);
  await app.waitFor(NEW, { state: "gone" });
  expect(screenTexts(app)).toContain("sent:q-new||1");
});

test("several options and the user's own words are sent together", async () => {
  const app = await openList();
  await app.press(`${OLD} >> id:question-option-0`);
  await app.press(`${OLD} >> id:question-option-1`);
  await app.type(`${OLD} >> id:question-answer-input`, "Europe first");
  await app.press(`${OLD} >> id:question-answer-send`);
  await app.waitFor(OLD, { state: "gone" });
  expect(screenTexts(app)).toContain("sent:q-old|Europe first|0+1");
});

test("a half-written answer stays when the list changes", async () => {
  const app = await openList();
  await app.type(`${OLD} >> id:question-answer-input`, "Not sure yet");
  await app.press("id:needs-harness-add");
  await app.waitFor("id:needs-you-question-q-added");
  expect(app.value(`${OLD} >> id:question-answer-input`)).toBe("Not sure yet");
});

test("the questions of one call keep the order they were asked in", async () => {
  const app = await openList();
  const texts = screenTexts(app);
  expect(texts.indexOf("First of one call?")).toBeLessThan(texts.indexOf("Second of one call?"));
});

test("a question without the new fields is answered in the user's own words", async () => {
  const app = await openList();
  const row = "id:needs-you-question-q-plain";
  expect(app.shows(`${row} >> id:question-option-0`)).toBe(false);
  await app.type(`${row} >> id:question-answer-input`, "Yes, keep it");
  await app.press(`${row} >> id:question-answer-send`);
  await app.waitFor(row, { state: "gone" });
  expect(screenTexts(app)).toContain("sent:q-plain|Yes, keep it|");
});

test("Dismiss withdraws the question without answering it", async () => {
  const app = await openList();
  await app.press(`${NEW} >> id:question-dismiss`);
  await app.waitFor(NEW, { state: "gone" });
  expect(screenTexts(app)).toContain("sent:dismissed:q-new");
  expect(screenTexts(app)).toContain("NEEDS YOU · 5");
});
