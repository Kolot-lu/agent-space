import { expect, open, test } from "nsh/test";

test("a chip follows a selection and a label that change after it is shown", async () => {
  const app = await open("./tests/chip-harness.tsx", { platform: "macos", width: 480, height: 320 });
  await app.waitFor("id:chip-here");
  expect(app.accessibility("id:chip-here")?.selected).toBe(true);
  await app.press("id:chip-choose-other");
  await app.waitUntil(() => app.accessibility("id:chip-here")?.selected !== true);
  expect(app.accessibility("id:chip-note")?.label).toBe("there");
});
