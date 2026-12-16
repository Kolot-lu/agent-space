/**
 * Live coordinator identity: preview tile follows monogram → emoji → undo.
 */
import { expect, open, test } from "nsh/test";

async function openLive() {
  const app = await open("./tests/test-project-live-identity.tsx", {
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:project-general-root");
  return app;
}

test("preview tile shows emoji after coordinator edit and monogram after Undo", async () => {
  const app = await openLive();
  expect(app.shows("id:project-general-icon-preview-monogram")).toBe(true);
  expect(app.shows("id:project-general-icon-preview-emoji")).toBe(false);

  await app.press("id:live-fire-coordinator");
  await app.waitFor("id:project-general-icon-preview-emoji");
  expect(app.shows("id:project-general-icon-preview-monogram")).toBe(false);
  expect(app.shows("id:project-general-icon-coordinator")).toBe(true);
  expect(app.shows("id:project-general-description-coordinator")).toBe(true);
  const afterTexts = app.texts().map(String);
  expect(afterTexts.some((item) => item.includes("🚀"))).toBe(true);

  await app.press("id:project-general-icon-coordinator-undo");
  await app.waitFor("id:project-general-icon-preview-monogram");
  expect(app.shows("id:project-general-icon-preview-emoji")).toBe(false);
  await app.waitFor("id:project-general-restored");
});
