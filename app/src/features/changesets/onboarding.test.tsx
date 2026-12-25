import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import { SECRET_VALUE_LEAK } from "./changeset-fixtures";

const SIZE = { platform: "macos", width: 1100, height: 900 } as const;

function hasText(app: { texts: () => unknown[] }, part: string): boolean {
  return appTexts(app).some((text) => text.includes(part));
}

test("a project that never ran onboarding shows the start state and scans on Start", async () => {
  const app = await open("./changeset-harness-onboard.tsx", SIZE);
  await app.waitFor("id:onboarding-start");
  expect(app.shows("id:changeset-review-root")).toBe(false);
  expect(hasText(app, "1 repo found")).toBe(false);
  await app.press("id:onboarding-start");
  await app.waitUntil(() => hasText(app, "1 repo found"));
  expect(hasText(app, "2 rule files")).toBe(true);
  expect(hasText(app, "1 .env file · agents never read them")).toBe(true);
  await app.waitFor("id:changeset-review-root");
  expect(app.shows("id:onboarding-last-run")).toBe(true);
});

test("opening onboarding shows the latest run without starting a new one", async () => {
  const app = await open("./changeset-harness-onboard-last.tsx", SIZE);
  await app.waitFor("id:onboarding-last-run");
  expect(hasText(app, "Last run: 2 h ago")).toBe(true);
  expect(app.shows("id:onboarding-start")).toBe(false);
  await app.waitFor("id:changeset-review-root");
  expect(hasText(app, "Your file · agents never read it")).toBe(true);
  expect(hasText(app, "Template")).toBe(true);
  expect(hasText(app, "Offered for import")).toBe(false);
  expect(hasText(app, "Usable as project icon")).toBe(true);
  expect(hasText(app, "Found · cannot be used (PNG or JPEG only)")).toBe(true);
  expect(hasText(app, "2 icon files · 1 usable")).toBe(true);
  expect(hasText(app, SECRET_VALUE_LEAK)).toBe(false);
});

test("the sheet puts pending items first and shows the applied icon with a preview", async () => {
  const app = await open("./changeset-harness-onboard-last.tsx", SIZE);
  await app.waitFor("id:changeset-item-3-icon-preview");
  expect(hasText(app, "Use logo.png as the project icon")).toBe(true);
  expect(app.shows("id:changeset-group-autonomy-waiting")).toBe(true);
  expect(app.shows("id:changeset-item-1-approve")).toBe(true);
  expect(app.shows("id:changeset-group-project-waiting")).toBe(false);
  expect(app.shows("id:changeset-item-3-approve")).toBe(false);
  expect(app.shows("id:changeset-item-3-undo")).toBe(true);
});

test("Run again starts a new scan", async () => {
  const app = await open("./changeset-harness-onboard-last.tsx", SIZE);
  await app.waitFor("id:onboarding-run-again");
  await app.press("id:onboarding-run-again");
  await app.waitUntil(() => hasText(app, "Last run: now"));
});

test("an onboarding error is shown inline", async () => {
  const app = await open("./changeset-harness-onboard-fail.tsx", SIZE);
  await app.waitFor("id:onboarding-start");
  await app.press("id:onboarding-start");
  await app.waitFor("id:onboarding-error");
  expect(hasText(app, "scan failed")).toBe(true);
  expect(app.shows("id:changeset-review-root")).toBe(false);
});
