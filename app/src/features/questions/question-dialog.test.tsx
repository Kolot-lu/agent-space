import { expect, open, test } from "nsh/test";
import { FIRST_ID, LONG_LABEL } from "./question-dialog-fixtures";
import { appTexts } from "./question-test-texts";

async function launch(entry: string, width = 1000) {
  const app = await open(entry, { platform: "macos", width, height: 900 });
  await app.waitFor(`id:needs-you-question-${FIRST_ID}`);
  return app;
}

async function openDialog(entry: string, width = 1000) {
  const app = await launch(entry, width);
  await app.press(`id:needs-you-answer-${FIRST_ID}`);
  await app.waitFor("id:question-dialog");
  return app;
}

function has(app: { texts: () => unknown[] }, part: string): boolean {
  return appTexts(app).some((text) => text.includes(part));
}

/** A disabled button refuses the press. */
async function refuses(app: { press: (selector: string) => Promise<unknown> }, selector: string) {
  try {
    await app.press(selector);
  } catch (error) {
    return String(error).includes("is disabled");
  }
  return false;
}

test("the card is short: no options and no answer field", async () => {
  const app = await launch("./question-dialog-single.tsx");
  expect(has(app, "Should checkout show prices including VAT?")).toBe(true);
  expect(has(app, LONG_LABEL)).toBe(false);
  // The preview of the context reads as text, not as Markdown source.
  expect(has(app, "Today the cart shows net prices.")).toBe(true);
  expect(has(app, "**Today**")).toBe(false);
  expect(app.shows("id:question-answer-input-0")).toBe(false);
  expect(app.shows("id:question-dialog")).toBe(false);
});

test("long labels and unbroken text wrap inside the dialog", async () => {
  for (const width of [1000, 480]) {
    const app = await openDialog("./question-dialog-single.tsx", width);
    const dialog = app.layout("id:question-dialog")!;
    const option = app.layout("id:question-option-0-0")!;
    const short = app.layout("id:question-option-0-1")!;
    expect(dialog.width).toBeLessThanOrEqual(Math.min(600, width * 0.92));
    expect(option.x + option.width).toBeLessThanOrEqual(dialog.x + dialog.width);
    // Wrapped onto more lines, not cut: the row grew.
    expect(option.height).toBeGreaterThan(short.height * 2);
    const context = app.layout("id:question-context-0")!;
    expect(context.x + context.width).toBeLessThanOrEqual(dialog.x + dialog.width);
    expect(has(app, "Recommended")).toBe(true);
  }
});

test("choosing does not send; Send sends the choice, the words and the rule", async () => {
  const app = await openDialog("./question-dialog-single.tsx");
  expect(await refuses(app, "id:question-answer-send")).toBe(true);
  await app.press("id:question-option-0-0");
  await app.press("id:question-option-0-1");
  expect(has(app, "answer:")).toBe(false);
  await app.type("id:question-answer-input-0", "Only in the cart.");
  await app.press("id:question-save-as-rule-0");
  await app.press("id:question-answer-send");
  await app.waitUntil(() => has(app, "answer:0|Only in the cart.|1|rule"));
  await app.waitUntil(() => !app.shows("id:question-dialog"));
});

test("several questions are one card and one dialog; Send needs every answer", async () => {
  const app = await launch("./question-dialog-several.tsx");
  expect(has(app, "3 questions")).toBe(true);
  expect(has(app, "Which checks run before a merge?")).toBe(false);
  await app.press(`id:needs-you-answer-${FIRST_ID}`);
  await app.waitFor("id:question-form-2");
  await app.press("id:question-option-0-0");
  await app.press("id:question-option-1-2");
  await app.press("id:question-option-1-0");
  expect(has(app, "Needs an answer")).toBe(true);
  expect(await refuses(app, "id:question-answer-send")).toBe(true);
  await app.type("id:question-answer-input-2", "Autumn");
  await app.keyboard.press("mod+enter");
  await app.waitUntil(() => has(app, "answer:2|Autumn||"));
  expect(has(app, "answer:0||0|")).toBe(true);
  expect(has(app, "answer:1||0,2|")).toBe(true);
  await app.waitUntil(() => !app.shows("id:question-dialog"));
});

test("the draft is kept after the dialog is closed", async () => {
  const app = await openDialog("./question-dialog-single.tsx");
  await app.press("id:question-option-0-1");
  await app.type("id:question-answer-input-0", "Half written");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:question-dialog"));
  await app.press(`id:needs-you-answer-${FIRST_ID}`);
  await app.waitFor("id:question-dialog");
  await app.press("id:question-answer-send");
  await app.waitUntil(() => has(app, "answer:0|Half written|1|"));
});

test("a question answered elsewhere closes the form with a note", async () => {
  const app = await openDialog("./question-dialog-single.tsx");
  await app.keyboard.press("mod+shift+k");
  await app.waitFor("id:question-dialog-closed");
  expect(app.shows("id:question-answer-input-0")).toBe(false);
  expect(app.shows("id:question-answer-send")).toBe(false);
  await app.press("id:question-dialog-close");
  await app.waitUntil(() => !app.shows("id:question-dialog"));
});

test("without a connection Send is off with the reason, and the draft stays", async () => {
  const app = await openDialog("./question-dialog-single.tsx");
  await app.type("id:question-answer-input-0", "Later then");
  await app.keyboard.press("mod+shift+d");
  await app.waitFor("id:question-dialog-offline");
  expect(await refuses(app, "id:question-answer-send")).toBe(true);
  expect(app.value("id:question-answer-input-0")).toBe("Later then");
});

test("a failed send stays in the dialog with the error", async () => {
  const app = await openDialog("./question-dialog-fail.tsx");
  await app.type("id:question-answer-input-0", "Use a mock.");
  await app.press("id:question-answer-send");
  await app.waitFor("id:question-answer-error");
  expect(has(app, "answer failed")).toBe(true);
});

test("Dismiss on the card withdraws every question of the call", async () => {
  const app = await launch("./question-dialog-several.tsx");
  await app.press(`id:needs-you-dismiss-${FIRST_ID}`);
  await app.waitUntil(() => has(app, "cancel:2"));
});
