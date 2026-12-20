import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import {
  HISTORY_APPLIED_ID,
  HISTORY_FAILED_ID,
  HISTORY_PENDING_ID,
  HISTORY_UNDONE_ID,
  SECRET_KEY_A,
  SECRET_KEY_B,
  SECRET_VALUE_LEAK,
} from "./changeset-fixtures";

async function openHistory() {
  const app = await open("./change-history-harness-run.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:change-history-root");
  await app.waitFor(`id:change-history-row-${HISTORY_PENDING_ID}`);
  return app;
}

test("history lists changesets newest first", async () => {
  const app = await openHistory();
  const texts = appTexts(app);
  const pendingAt = texts.findIndex((text) => text.includes("Import keys from .env"));
  const appliedAt = texts.findIndex((text) => text.includes("Set backend model"));
  const undoneAt = texts.findIndex((text) =>
    text.includes("Propose squash-merge rule"),
  );
  const failedAt = texts.findIndex((text) =>
    text.includes("Start code-map indexing"),
  );
  expect(pendingAt).toBeGreaterThan(-1);
  expect(appliedAt).toBeGreaterThan(pendingAt);
  expect(undoneAt).toBeGreaterThan(appliedAt);
  expect(failedAt).toBeGreaterThan(undoneAt);
});

test("Undo calls undoChange with no index", async () => {
  const app = await openHistory();
  await app.press(`id:change-history-undo-${HISTORY_APPLIED_ID}`);
  await app.waitUntil(() =>
    appTexts(app).some((text) => text.includes('"type":"undo_change"')),
  );
  const sent = appTexts(app).join("\n");
  expect(sent.includes('"type":"undo_change"')).toBe(true);
  expect(sent.includes(`"id":"${HISTORY_APPLIED_ID}"`)).toBe(true);
  expect(sent.includes('"index"')).toBe(false);
});

test("Review opens the route with the changeset id", async () => {
  const app = await openHistory();
  await app.press(`id:change-history-review-${HISTORY_PENDING_ID}`);
  await app.waitFor("id:changeset-review-root");
  expect(app.shows("id:changeset-review-root")).toBe(true);
});

test("expanding a row shows items and secret key names only", async () => {
  const app = await openHistory();
  await app.press(`id:change-history-toggle-${HISTORY_PENDING_ID}`);
  await app.waitFor(`id:change-history-items-${HISTORY_PENDING_ID}`);
  const rendered = appTexts(app).join(" | ");
  expect(rendered).toContain(SECRET_KEY_A);
  expect(rendered).toContain(SECRET_KEY_B);
  expect(rendered).not.toContain(SECRET_VALUE_LEAK);
});

test("changeset_changed reloads the list", async () => {
  const app = await openHistory();
  expect(
    appTexts(app).some((text) => text.includes("Reloaded applied change")),
  ).toBe(false);
  await app.press("id:change-history-harness-reload");
  await app.waitUntil(() =>
    appTexts(app).some((text) => text.includes("Reloaded applied change")),
  );
  expect(
    appTexts(app).some((text) => text.includes("Reloaded applied change")),
  ).toBe(true);
});

test("status pills cover pending applied undone and failed", async () => {
  const app = await openHistory();
  expect(app.shows(`id:change-history-status-${HISTORY_PENDING_ID}`)).toBe(true);
  expect(app.shows(`id:change-history-status-${HISTORY_UNDONE_ID}`)).toBe(true);
  expect(app.shows(`id:change-history-status-${HISTORY_FAILED_ID}`)).toBe(true);
  const joined = appTexts(app).join("\n");
  expect(joined.includes("Needs approval")).toBe(true);
  expect(joined.includes("Applied")).toBe(true);
  expect(joined.includes("Undone")).toBe(true);
  expect(joined.includes("Failed")).toBe(true);
});
