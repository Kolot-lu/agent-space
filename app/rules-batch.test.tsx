/**
 * Rules: the "Last coordinator batch" strip with Undo (restores the batch, then hides) and the
 * screen without it when the daemon reports no batch.
 */
import { expect, open, test } from "nsh/test";

function joined(app: { texts: () => readonly unknown[] }): string {
  return app
    .texts()
    .map((item) => String(item))
    .join("\n");
}

const SIZE = { platform: "macos" as const, width: 1440, height: 900 };

test("the strip names the batch and Undo restores it", async () => {
  const app = await open("./tests/test-rules-batch.tsx", SIZE);
  await app.waitFor("id:rules-batch-undo");
  expect(joined(app)).toContain("Last coordinator batch: approved 2, rejected 140 · 4 min ago");
  await app.press("id:rules-batch-undo");
  await app.waitFor("id:rules-batch-notice");
  const log = joined(app);
  expect(log).toContain('"type":"undo_rule_batch"');
  expect(log).toContain('"batch_id":"batch-1"');
  expect(log).toContain("Restored 1 rule to Proposed.");
  expect(log).not.toContain("Last coordinator batch");
});

test("no strip without a batch", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-tabs-proposed");
  expect(joined(app)).not.toContain("Last coordinator batch");
});
