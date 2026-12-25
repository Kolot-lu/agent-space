import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import { PROPOSED_SECRET_NAME } from "./changeset-fixture-secret";
import { SECRET_KEY_A, SECRET_KEY_B, SECRET_VALUE_LEAK } from "./changeset-fixtures";

async function openReview() {
  const app = await open("./changeset-harness-review.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:changeset-review-root");
  await app.waitFor("id:changeset-item-1");
  await app.waitUntil(() =>
    appTexts(app).some((text) => text.includes("Needs approval")),
  );
  return app;
}

test("Approve on one item calls approveChange with that index", async () => {
  const app = await openReview();
  await app.press("id:changeset-item-1-approve");
  await app.waitFor("id:changeset-item-1-undo");
  expectApproveCommand(app, true);
  expect(app.shows("id:changeset-item-1-approve")).toBe(false);
});

test("Approve all calls approveChange with no index", async () => {
  const app = await openReview();
  await app.press("id:changeset-review-approve-all");
  await app.waitFor("id:changeset-item-1-undo");
  expectApproveCommand(app, false);
});

test("after changeset_changed plus a reload the row shows Applied", async () => {
  const app = await openReview();
  expect(appTexts(app).some((text) => text.includes("Needs approval"))).toBe(
    true,
  );
  await app.press("id:changeset-harness-apply");
  await app.waitFor("id:changeset-item-1-undo");
  expect(appTexts(app).some((text) => text.includes("Applied"))).toBe(true);
  expect(
    appTexts(app).filter((text) => text.includes("Needs approval")).length,
  ).toBe(0);
});

test("legacy import row shows only key names and offers Reject only", async () => {
  const app = await openReview();
  await app.waitFor("id:changeset-item-3");
  const joined = appTexts(app).join("\n");
  expect(joined.includes("Legacy .env import (no longer supported)")).toBe(true);
  expect(joined.includes(SECRET_KEY_A)).toBe(true);
  expect(joined.includes(SECRET_KEY_B)).toBe(true);
  expect(joined.includes(SECRET_VALUE_LEAK)).toBe(false);
  expect(app.shows("id:changeset-item-3-reject")).toBe(true);
  expect(app.shows("id:changeset-item-3-approve")).toBe(false);
});

test("proposed secret row shows name, env, scope and value hidden", async () => {
  const app = await openReview();
  await app.waitFor("id:changeset-item-4");
  const joined = appTexts(app).join("\n");
  expect(joined.includes(`Add secret ${PROPOSED_SECRET_NAME}`)).toBe(true);
  expect(joined.includes("dev · repo scope · value hidden")).toBe(true);
  expect(app.shows("id:changeset-item-4-approve")).toBe(true);
  expect(app.shows("id:changeset-item-4-reject")).toBe(true);
});

function expectApproveCommand(
  app: { texts: () => unknown[] },
  withIndex: boolean,
): void {
  const sent = appTexts(app).join("\n");
  expect(sent.includes('"type":"approve_change"')).toBe(true);
  if (withIndex) {
    expect(sent.includes('"index":1')).toBe(true);
    return;
  }
  expect(sent.includes('"index"')).toBe(false);
}
