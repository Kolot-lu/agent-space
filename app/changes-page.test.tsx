/**
 * Project Changes page: sidebar item with a pending badge, normal navigation in and out,
 * the top-bar chip opening the same page, failed items with their reason.
 */
import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";
import { CHANGES_SUBTITLE } from "./src/features/changesets";
import { CP_FAILED_REASON } from "./tests/changes-page-fake";

const SIZE = { width: 1200, height: 900 };

async function openPage() {
  const app = await openHarness("./tests/test-changes-page.tsx", SIZE);
  await app.waitFor("id:workspace-nav-changes-count");
  return app;
}

test("the sidebar counts pending items and hides the badge at zero", async () => {
  const app = await openPage();
  expect(screenTexts(app)).toContain("4");
  const empty = await openHarness("./tests/test-changes-page-empty.tsx", SIZE);
  await empty.waitFor("id:workspace-nav-changes");
  await empty.wait(100);
  expect(empty.shows("id:workspace-nav-changes-count")).toBe(false);
});

test("the page opens from the sidebar and other items still navigate away", async () => {
  const app = await openPage();
  await app.press("id:workspace-nav-changes");
  await app.waitFor("id:changes-page-root");
  expect(screenTexts(app)).toContain(CHANGES_SUBTITLE);
  await app.press("id:workspace-nav-tasks");
  await app.waitUntil(() => !app.shows("id:changes-page-root"));
  await app.press("id:workspace-nav-changes");
  await app.waitFor("id:changes-page-root");
  await app.press("id:changeset-review-close");
  await app.waitUntil(() => !app.shows("id:changes-page-root"));
});

test("the top-bar chip opens the page on its changeset", async () => {
  const app = await openPage();
  await app.press("id:cp-open-roles");
  await app.waitFor("id:changes-page-root");
  await app.waitUntil(() =>
    screenTexts(app).some((text) => text.includes("Repo access · backend-implementer: write to backend")),
  );
  await app.press("id:workspace-nav-feed");
  await app.waitUntil(() => !app.shows("id:changes-page-root"));
});

test("a failed item shows why it failed and how much was imported", async () => {
  const app = await openPage();
  await app.press("id:workspace-nav-changes");
  await app.waitFor("id:changeset-item-0-error");
  expect(screenTexts(app)).toContain(CP_FAILED_REASON);
});
