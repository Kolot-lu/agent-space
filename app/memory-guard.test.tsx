import { expect, open, test } from "nsh/test";

test("warn banner shows at warn and dismisses", async () => {
  const app = await open("./tests/test-memory-banner.tsx");
  await app.waitFor("id:memory-warn-banner");
  await app.waitFor("id:memory-warn-text");
  await app.press("id:memory-warn-dismiss");
  await app.waitFor("id:memory-warn-banner", { state: "gone", timeout: 2000 });
});

test("ask dialog opens with newest heavy preselected", async () => {
  const app = await open("./tests/test-memory-ask.tsx");
  await app.waitFor("id:memory-ask-dialog");
  await app.waitFor("id:memory-ask-title");
  await app.waitFor("id:memory-ask-row-cmd-e2e");
  expect(app.enabled("id:memory-ask-kill")).toBe(true);
});

test("resources settings rejects warn ≥ act and saves valid limits", async () => {
  const app = await open("./tests/test-memory-resources.tsx");
  await app.waitFor("id:resources-settings");
  await app.waitFor("id:resources-warn-input");
  await app.clear("id:resources-warn-input");
  await app.type("id:resources-warn-input", "96");
  await app.waitFor("id:resources-warn-error");
  await app.clear("id:resources-warn-input");
  await app.type("id:resources-warn-input", "85");
  await app.clear("id:resources-act-input");
  await app.type("id:resources-act-input", "95");
  await app.press("id:resources-heavy-stepper-inc");
  await app.press("id:resources-save");
  await app.waitFor("text:3");
  expect(app.shows("id:resources-heavy-stepper-value")).toBe(true);
});
