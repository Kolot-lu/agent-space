/**
 * Visual review shots for Memory search, records and inspector.
 * Set `KAS_SCREENSHOT_DIR` to a writable folder to save PNGs; unset → skipped.
 */
import process from "process";
import { open, test } from "nsh/test";

const SCREENSHOT_DIR = (process.env.KAS_SCREENSHOT_DIR ?? "").trim();
const SIZE = {
  platform: "macos" as const,
  width: 1440,
  height: 900,
};

async function takeOrSkip(
  shot: () => Promise<unknown>,
): Promise<"taken" | "skipped"> {
  try {
    await shot();
    return "taken";
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (message.includes("real platform")) {
      return "skipped";
    }
    throw error;
  }
}

test("screenshots of Memory search, records and dialogs", async () => {
  if (SCREENSHOT_DIR === "") {
    return;
  }

  const results = await open("./tests/test-memory-records.tsx", {
    ...SIZE,
    colorScheme: "light",
  });
  await results.waitFor("id:memory-search");
  await results.type("id:memory-search", "idempotency");
  await results.waitFor("D-9 Idempotency keys on POST /orders");
  await results.press("D-9 Idempotency keys on POST /orders");
  await results.waitFor("id:memory-history");
  const first = await takeOrSkip(() =>
    results.screenshot(`${SCREENSHOT_DIR}/memory-results-light.png`),
  );
  if (first === "skipped") {
    return;
  }

  const dark = await open("./tests/test-memory-records.tsx", {
    ...SIZE,
    colorScheme: "dark",
  });
  await dark.waitFor("id:memory-search");
  await dark.type("id:memory-search", "idempotency");
  await dark.waitFor("D-9 Idempotency keys on POST /orders");
  await dark.press("D-9 Idempotency keys on POST /orders");
  await dark.waitFor("id:memory-history");
  await takeOrSkip(() =>
    dark.screenshot(`${SCREENSHOT_DIR}/memory-results-dark.png`),
  );

  const plan = await open("./tests/test-memory-records.tsx", {
    ...SIZE,
    colorScheme: "light",
  });
  await plan.waitFor("id:memory-search");
  await plan.type("id:memory-search", "login form");
  await plan.waitFor("id:memory-chip-plan");
  await plan.press("id:memory-chip-plan");
  await plan.waitFor("Login form");
  await takeOrSkip(() =>
    plan.screenshot(`${SCREENSHOT_DIR}/memory-plan-light.png`),
  );

  const symbol = await open("./tests/test-memory-records.tsx", {
    ...SIZE,
    colorScheme: "light",
  });
  await symbol.waitFor("id:memory-search");
  await symbol.type("id:memory-search", "idempotency");
  await symbol.waitFor("fn check_idempotency_key");
  await symbol.press("fn check_idempotency_key");
  await symbol.waitFor("id:memory-inspector-hit");
  await takeOrSkip(() =>
    symbol.screenshot(`${SCREENSHOT_DIR}/memory-symbol-light.png`),
  );

  const decisions = await open("./tests/test-memory-records.tsx", {
    ...SIZE,
    colorScheme: "light",
  });
  await decisions.waitFor("id:memory-chip-decision");
  await decisions.press("id:memory-chip-decision");
  await decisions.waitFor("D-9 Idempotency keys on POST /orders");
  await takeOrSkip(() =>
    decisions.screenshot(`${SCREENSHOT_DIR}/memory-decisions-light.png`),
  );

  const none = await open("./tests/test-memory-records.tsx", {
    ...SIZE,
    colorScheme: "light",
  });
  await none.waitFor("id:memory-search");
  await none.type("id:memory-search", "zzzz-no-match");
  await none.waitFor("id:memory-empty-results");
  await takeOrSkip(() =>
    none.screenshot(`${SCREENSHOT_DIR}/memory-no-results-light.png`),
  );

  const empty = await open("./tests/test-memory-no-records.tsx", {
    ...SIZE,
    colorScheme: "light",
  });
  await empty.waitFor("id:memory-empty-records");
  await takeOrSkip(() =>
    empty.screenshot(`${SCREENSHOT_DIR}/memory-no-records-light.png`),
  );

  const editing = await open("./tests/test-memory-records.tsx", {
    ...SIZE,
    colorScheme: "light",
  });
  await editing.waitFor("D-9 Idempotency keys on POST /orders");
  await editing.press("D-9 Idempotency keys on POST /orders");
  await editing.waitFor("id:memory-edit");
  await editing.press("id:memory-edit");
  await editing.waitFor("id:memory-edit-body");
  await takeOrSkip(() =>
    editing.screenshot(`${SCREENSHOT_DIR}/memory-editing-light.png`),
  );

  const del = await open("./tests/test-memory-records.tsx", {
    ...SIZE,
    colorScheme: "light",
  });
  await del.waitFor("D-9 Idempotency keys on POST /orders");
  await del.press("D-9 Idempotency keys on POST /orders");
  await del.waitFor("id:memory-delete");
  await del.press("id:memory-delete");
  await del.waitFor("id:memory-delete-dialog");
  await takeOrSkip(() =>
    del.screenshot(`${SCREENSHOT_DIR}/memory-delete-light.png`),
  );

  const add = await open("./tests/test-memory-records.tsx", {
    ...SIZE,
    colorScheme: "light",
  });
  await add.waitFor("id:memory-add");
  await add.press("id:memory-add");
  await add.waitFor("id:memory-add-dialog");
  await add.press("id:memory-add-submit");
  await add.waitFor("id:memory-add-title-error");
  await takeOrSkip(() =>
    add.screenshot(`${SCREENSHOT_DIR}/memory-add-error-light.png`),
  );
});
