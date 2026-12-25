/**
 * Rules → Proposed: Approve all (confirm, progress, stop on error) and coordinator triage.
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

async function openProposed(file: string) {
  const app = await open(file, SIZE);
  await app.waitFor("id:rules-tabs-proposed");
  await app.press("id:rules-tabs-proposed");
  await app.waitFor("id:rules-approve-all");
  return app;
}

test("Approve all confirms with the count, then approves every proposal", async () => {
  const app = await openProposed("./tests/test-rules.tsx");
  expect(joined(app)).toContain("Approve all (2)");
  await app.press("id:rules-approve-all");
  await app.waitFor("id:rules-approve-all-confirm-yes");
  expect(joined(app)).toContain("Approve all 2 proposed rules?");
  await app.press("id:rules-approve-all-confirm-yes");
  await app.waitFor("id:rules-empty-proposed");
  const log = joined(app);
  expect(log).toContain(`"rule_id":"${RULE_IDS.proposedE2e}"`);
  expect(log).toContain(`"rule_id":"${RULE_IDS.proposedHandlers}"`);
});

test("Cancel in the confirm approves nothing", async () => {
  const app = await openProposed("./tests/test-rules.tsx");
  await app.press("id:rules-approve-all");
  await app.waitFor("id:rules-approve-all-cancel");
  await app.press("id:rules-approve-all-cancel");
  expect(joined(app)).not.toContain('"type":"approve_rule"');
});

test("Approve all stops on the first error and says how many went through", async () => {
  const app = await openProposed("./tests/test-rules-approve-fail.tsx");
  await app.press("id:rules-approve-all");
  await app.waitFor("id:rules-approve-all-confirm-yes");
  await app.press("id:rules-approve-all-confirm-yes");
  await app.waitFor("id:rules-approve-all-error");
  expect(joined(app)).toContain("Approved 1 of 2: Rule store is busy.");
});

test("Triage sends the proposals to the running coordinator and points at the Feed", async () => {
  const app = await openProposed("./tests/test-rules.tsx");
  await app.press("id:rules-triage-open");
  await app.waitFor("id:rules-triage-send");
  expect(joined(app)).not.toContain("No coordinator is running");
  await app.press("id:rules-triage-send");
  await app.waitUntil(() => joined(app).includes("The coordinator answers in the Feed"));
  const log = joined(app);
  expect(log).toContain('"type":"send_to_coordinator"');
  expect(log).toContain(RULE_IDS.proposedE2e);
  expect(log).toContain("post_status");
});

test("Triage without a coordinator says sending will start one", async () => {
  const app = await openProposed("./tests/test-rules-no-coordinator.tsx");
  await app.press("id:rules-triage-open");
  await app.waitFor("id:rules-triage-send");
  expect(joined(app)).toContain("No coordinator is running; sending will start one.");
  expect(joined(app)).toContain("Start coordinator and send");
});
