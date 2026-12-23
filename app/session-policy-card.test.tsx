import { expect, open, test } from "nsh/test";

function joined(app: Awaited<ReturnType<typeof open>>): string {
  return app.texts().join("\n");
}

async function openResources(file: string) {
  return open(file, { platform: "macos", width: 1200, height: 1400 });
}

test("agent sessions card shows the stored policy and the automatic cap", async () => {
  const app = await openResources("./tests/test-resources-personal.tsx");
  await app.waitFor("id:session-policy-cap-seg");
  expect(joined(app)).toContain("Agent sessions");
  expect(joined(app)).toContain(
    "Closed agents keep their history and workspace and wake on the next message.",
  );
  expect(joined(app)).toContain("Automatic: 6 on this device, from free memory.");
  expect(joined(app)).toContain("Never");
  expect(joined(app)).toContain("2 h");
});

test("changing the worker timeout saves the policy at once", async () => {
  const app = await openResources("./tests/test-resources-personal.tsx");
  await app.waitFor("id:session-policy-worker-seg-30");
  await app.press("id:session-policy-worker-seg-30");
  await app.waitUntil(
    () =>
      joined(app).includes('"type":"set_session_policy"') &&
      joined(app).includes('"worker_idle_minutes":30'),
  );
});

test("manual cap shows the stepper and switching to Manual starts from the automatic cap", async () => {
  const manual = await openResources("./tests/test-resources-manual.tsx");
  await manual.waitFor("id:session-policy-cap-stepper");
  expect(joined(manual)).toContain("More agents wait in a queue and start when a session closes.");

  const auto = await openResources("./tests/test-resources-personal.tsx");
  await auto.waitFor("id:session-policy-cap-seg-manual");
  await auto.press("id:session-policy-cap-seg-manual");
  await auto.waitFor("id:session-policy-cap-stepper");
  await auto.waitUntil(() => joined(auto).includes('"live_cap":{"type":"manual","cap":6}'));
});
