/**
 * Interaction coverage for Memory search, records, inspector and Add record.
 */
import { expect, open, test } from "nsh/test";

function joined(app: { texts: () => readonly unknown[] }): string {
  return app.texts().map((item) => String(item)).join("\n");
}

const SIZE = { platform: "macos" as const, width: 1440, height: 900 };

test("browse lists records and chip counts, Decisions filters kinds", async () => {
  const app = await open("./tests/test-memory-records.tsx", SIZE);
  await app.waitFor("id:memory-search");
  await app.waitFor("D-9 Idempotency keys on POST /orders");
  const texts = joined(app);
  expect(texts).toContain("All");
  expect(texts).toContain("Decisions");
  expect(app.shows("id:memory-chip-all")).toBe(true);
  expect(texts).toContain("Facts");
  expect(texts).not.toContain("0.85");
  expect(app.shows("id:memory-chip-summary")).toBe(false);
  expect(app.shows("id:memory-chip-symbol")).toBe(false);
  await app.press("id:memory-chip-decision");
  await app.waitUntil(() =>
    joined(app).includes('"kinds":["decision"]'),
  );
  expect(joined(app)).toContain("D-9 Idempotency keys on POST /orders");
  expect(joined(app)).not.toContain("Stripe retries webhooks");
});

test("search sends the query and shows scores", async () => {
  const app = await open("./tests/test-memory-records.tsx", SIZE);
  await app.waitFor("id:memory-search");
  await app.type("id:memory-search", "idempotency");
  await app.waitUntil(() => joined(app).includes('"query":"idempotency"'));
  await app.waitFor("fn check_idempotency_key");
  expect(app.shows("id:memory-chip-symbol")).toBe(true);
  expect(joined(app)).toContain("0.88");
  const texts = joined(app);
  expect(texts.indexOf("0.90")).toBeLessThan(texts.indexOf("0.88"));
  expect(texts.indexOf("0.88")).toBeLessThan(texts.indexOf("0.85"));
});

test("symbol hit has no Edit, Delete or History", async () => {
  const app = await open("./tests/test-memory-records.tsx", SIZE);
  await app.waitFor("id:memory-search");
  await app.type("id:memory-search", "idempotency");
  await app.waitFor("fn check_idempotency_key");
  await app.press("fn check_idempotency_key");
  await app.waitFor("id:memory-inspector-hit");
  expect(app.shows("id:memory-edit")).toBe(false);
  expect(app.shows("id:memory-delete")).toBe(false);
  expect(app.shows("id:memory-history")).toBe(false);
  expect(joined(app)).toContain("crates/orders/src/api/create.rs:42");
});

test("selecting a decision shows superseded history", async () => {
  const app = await open("./tests/test-memory-records.tsx", SIZE);
  await app.waitFor("D-9 Idempotency keys on POST /orders");
  await app.press("D-9 Idempotency keys on POST /orders");
  await app.waitFor("id:memory-inspector-title");
  await app.waitUntil(() =>
    joined(app).includes("Generate a UUID per request"),
  );
  expect(joined(app)).toContain("supersedes D-4");
  expect(joined(app)).toContain("coordinator");
});

test("edit sends supersede and shows the old version", async () => {
  const app = await open("./tests/test-memory-records.tsx", SIZE);
  await app.waitFor("D-9 Idempotency keys on POST /orders");
  await app.press("D-9 Idempotency keys on POST /orders");
  await app.waitUntil(() =>
    joined(app).includes("Generate a UUID per request"),
  );
  await app.press("id:memory-edit");
  await app.waitFor("id:memory-edit-body");
  await app.type("id:memory-edit-body", " Updated.");
  await app.press("id:memory-edit-save");
  await app.waitUntil(() =>
    joined(app).includes("supersede_memory_record"),
  );
  await app.waitUntil(() => joined(app).includes("Superseded"));
});

test("delete confirms and sends retire", async () => {
  const app = await open("./tests/test-memory-records.tsx", SIZE);
  await app.waitFor("D-7 Money as integer cents");
  await app.press("D-7 Money as integer cents");
  await app.waitFor("id:memory-delete");
  await app.press("id:memory-delete");
  await app.waitFor("id:memory-delete-dialog");
  await app.press("id:memory-delete-confirm");
  await app.waitUntil(() => joined(app).includes("retire_memory_record"));
  await app.waitUntil(() => !joined(app).includes("D-7 Money as integer cents"));
});

test("Add record validates then remembers", async () => {
  const app = await open("./tests/test-memory-records.tsx", SIZE);
  await app.waitFor("id:memory-add");
  await app.press("id:memory-add");
  await app.waitFor("id:memory-add-dialog");
  await app.press("id:memory-add-submit");
  await app.waitFor("id:memory-add-title-error");
  expect(joined(app)).toContain("Enter a title.");
  await app.type("id:memory-add-title", "Cache catalog prices");
  await app.type("id:memory-add-body", "Catalog reads are cached for 30 seconds.");
  await app.press("id:memory-add-submit");
  await app.waitUntil(() =>
    joined(app).includes("remember_memory_record"),
  );
  await app.waitFor("Cache catalog prices");
});

test("no results and no records empty states", async () => {
  const search = await open("./tests/test-memory-records.tsx", SIZE);
  await search.waitFor("id:memory-search");
  await search.type("id:memory-search", "zzzz-no-match");
  await search.waitFor("id:memory-empty-results");
  expect(joined(search)).toContain("No results");
  expect(joined(search)).toContain("Its details and history appear here.");

  const empty = await open("./tests/test-memory-no-records.tsx", SIZE);
  await empty.waitFor("id:memory-empty-records");
  expect(joined(empty)).toContain("No records yet");
  expect(empty.shows("id:memory-inspector-empty")).toBe(false);
});

test("clearing search resets a summary or symbol chip to All", async () => {
  const app = await open("./tests/test-memory-records.tsx", SIZE);
  await app.waitFor("id:memory-search");
  await app.type("id:memory-search", "idempotency");
  await app.waitFor("id:memory-chip-symbol");
  await app.press("id:memory-chip-symbol");
  await app.waitUntil(() => joined(app).includes('"kinds":["symbol"]'));
  await app.clear("id:memory-search");
  await app.waitUntil(() => app.shows("id:memory-chip-symbol") === false);
  await app.waitUntil(() => {
    const log = joined(app);
    return (
      log.lastIndexOf('"query":""') > log.lastIndexOf('"kinds":["symbol"]')
    );
  });
  expect(joined(app)).toContain("D-9 Idempotency keys on POST /orders");
  expect(app.shows("id:memory-chip-all")).toBe(true);
});

test("daemon bad_request and invalid_transition show inline", async () => {
  const add = await open("./tests/test-memory-records.tsx", SIZE);
  await add.waitFor("id:memory-add");
  await add.press("id:memory-add");
  await add.waitFor("id:memory-add-dialog");
  await add.type("id:memory-add-title", "Reject me");
  await add.type("id:memory-add-body", "This title is rejected by the daemon.");
  await add.press("id:memory-add-submit");
  await add.waitFor("id:memory-add-submit-error");
  expect(joined(add)).toContain("Title must be unique.");

  const retire = await open("./tests/test-memory-records.tsx", SIZE);
  await retire.waitFor("D-9 Idempotency keys on POST /orders");
  await retire.press("D-9 Idempotency keys on POST /orders");
  await retire.waitFor("id:memory-delete");
  await retire.press("id:memory-delete");
  await retire.waitFor("id:memory-delete-dialog");
  await retire.press("id:memory-delete-confirm");
  await retire.waitFor("id:memory-record-error");
  expect(joined(retire)).toContain("This record cannot be retired.");
});

test("memory_changed refetches the list", async () => {
  const app = await open("./tests/test-memory-records.tsx", SIZE);
  await app.waitFor("D-9 Idempotency keys on POST /orders");
  await app.press("id:memory-push-changed");
  await app.waitFor("id:memory-empty-records");
});
