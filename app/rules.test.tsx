/**
 * Interaction coverage for the Rules screen tabs, inspector and hygiene actions.
 */
import { expect, open, test } from "nsh/test";
import { RULE_IDS } from "./tests/rules-sample";

function joined(app: { texts: () => readonly unknown[] }): string {
  return app
    .texts()
    .map((item) => String(item))
    .join("\n");
}

const SIZE = { platform: "macos" as const, width: 1440, height: 900 };

test("tabs and counters come from the fake daemon", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-counters");
  const texts = joined(app);
  expect(texts).toContain("9 active");
  expect(texts).toContain("2 proposed");
  expect(texts).toContain("1 conflict");
  expect(texts).not.toContain("1 conflicts");
  expect(texts).toContain("2 stale");
  expect(app.shows("id:rules-tabs-active")).toBe(true);
  expect(texts).toContain("Use thiserror in libraries, anyhow only in the daemon");
});

test("Active scope and tag filters hide other rows", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("Squash-merge task branches into main");
  await app.press("id:rules-scope-role");
  await app.waitUntil(() =>
    joined(app).includes("Frontend uses only primitives from app/src/ui/"),
  );
  expect(joined(app)).not.toContain("Squash-merge task branches into main");
  await app.press("id:rules-scope-all");
  await app.press("id:rules-tag-git");
  await app.waitUntil(() =>
    joined(app).includes("Squash-merge task branches into main"),
  );
  expect(joined(app)).not.toContain(
    "Use thiserror in libraries, anyhow only in the daemon",
  );
});

test("inspector shows history and Advice only", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("Use thiserror in libraries, anyhow only in the daemon");
  await app.press("Use thiserror in libraries, anyhow only in the daemon");
  await app.waitFor("id:rules-inspector-title");
  await app.waitFor("id:rules-history");
  expect(joined(app)).toContain("Use thiserror for errors.");
  await app.press("Never log request bodies under /payments");
  await app.waitFor("id:rules-advice-only");
  expect(joined(app)).toContain("Advice only — nothing checks this rule");
  expect(app.shows("id:rules-turn-into-check")).toBe(true);
});

test("Approve activates a proposal", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-tabs-proposed");
  await app.press("id:rules-tabs-proposed");
  await app.waitFor("Never start e2e tests while another heavy suite runs");
  await app.press(`id:rules-approve-${RULE_IDS.proposedE2e}`);
  await app.waitUntil(() =>
    joined(app).includes('"type":"approve_rule"'),
  );
});

test("Approve with edit sends the edited fields", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-tabs-proposed");
  await app.press("id:rules-tabs-proposed");
  await app.waitFor(`id:rules-proposed-edit-${RULE_IDS.proposedHandlers}`);
  await app.press(`id:rules-proposed-edit-${RULE_IDS.proposedHandlers}`);
  await app.waitFor("id:rules-sheet-title");
  await app.type("id:rules-sheet-title", " always");
  await app.press("id:rules-sheet-save");
  await app.waitUntil(() => joined(app).includes('"edit":'));
});

test("Reject with a reason sends reject_rule", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-tabs-proposed");
  await app.press("id:rules-tabs-proposed");
  await app.waitFor(`id:rules-reject-${RULE_IDS.proposedE2e}`);
  await app.press(`id:rules-reject-${RULE_IDS.proposedE2e}`);
  await app.waitFor("id:rules-reason-text");
  await app.type("id:rules-reason-text", "already covered");
  await app.press("id:rules-reason-submit");
  await app.waitUntil(() =>
    joined(app).includes('"reason":"already covered"'),
  );
});

test("Keep A retires rule B", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-tabs-conflicts");
  await app.press("id:rules-tabs-conflicts");
  await app.waitFor(`id:rules-keep-a-${RULE_IDS.squash}`);
  await app.press(`id:rules-keep-a-${RULE_IDS.squash}`);
  await app.waitUntil(() =>
    joined(app).includes(`"rule_id":"${RULE_IDS.mergeKeep}"`),
  );
});

test("Stale Confirm and Retire send the matching commands", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-tabs-stale");
  await app.press("id:rules-tabs-stale");
  await app.waitFor("id:rules-stale-footnote");
  expect(joined(app)).toContain("8 weeks");
  expect(joined(app)).toContain("Not matched by any task for 8 weeks");
  expect(joined(app)).toContain("Check file is gone: clippy.toml");
  expect(joined(app)).toContain("Not confirmed for 12 weeks");
  await app.press(`id:rules-confirm-${RULE_IDS.staleCart}`);
  await app.waitUntil(() => joined(app).includes('"type":"confirm_rule"'));
  await app.press(`id:rules-stale-retire-${RULE_IDS.staleReqwest}`);
  await app.waitFor("id:rules-reason-submit");
  await app.press("id:rules-reason-submit");
  await app.waitUntil(() => joined(app).includes('"type":"retire_rule"'));
});

test("Add sheet shows a CheckRule duplicate and still saves", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("id:rules-add");
  await app.press("id:rules-add");
  await app.waitFor("id:rules-sheet-title");
  await app.type(
    "id:rules-sheet-title",
    "Use thiserror in libraries",
  );
  await app.waitFor("id:rules-sheet-issues");
  expect(joined(app)).toContain("Possible duplicate of");
  await app.press("id:rules-sheet-save");
  await app.waitUntil(() => joined(app).includes('"type":"add_rule"'));
});

test("EditRule check passes exclude for the edited rule", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("Use thiserror in libraries, anyhow only in the daemon");
  await app.press("Use thiserror in libraries, anyhow only in the daemon");
  await app.waitFor("id:rules-edit");
  await app.press("id:rules-edit");
  await app.waitFor("id:rules-sheet-title");
  await app.type("id:rules-sheet-title", ".");
  await app.waitUntil(() =>
    joined(app).includes(`"exclude":"${RULE_IDS.thiserror}"`),
  );
});

test("rules_changed refreshes the open list and inspector", async () => {
  const app = await open("./tests/test-rules.tsx", SIZE);
  await app.waitFor("Use thiserror in libraries, anyhow only in the daemon");
  await app.press("Use thiserror in libraries, anyhow only in the daemon");
  await app.waitFor("id:rules-inspector-title");
  await app.press("id:rules-push-changed");
  await app.waitUntil(() =>
    joined(app).includes(
      "Use thiserror in libraries, anyhow only in the daemon (live)",
    ),
  );
});

test("each tab has an empty state", async () => {
  const app = await open("./tests/test-rules-empty.tsx", SIZE);
  await app.waitFor("id:rules-empty-active");
  expect(app.shows("id:rules-scope-all")).toBe(false);
  expect(app.shows("id:rules-inspector-empty")).toBe(false);
  await app.press("id:rules-tabs-proposed");
  await app.waitFor("id:rules-empty-proposed");
  await app.press("id:rules-tabs-conflicts");
  await app.waitFor("id:rules-empty-conflicts");
  await app.press("id:rules-tabs-stale");
  await app.waitFor("id:rules-empty-stale");
});
