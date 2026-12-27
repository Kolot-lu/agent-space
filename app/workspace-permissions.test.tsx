import { expect, test } from "nsh/test";
import { openHarness, screenTexts } from "./harness";

test("permissions inbox lists pending, answers with option_id, removes on saved", async () => {
  const app = await openHarness("./tests/test-permissions.tsx", {
    width: 1200,
    height: 800,
  });
  await app.waitFor("id:needs-you-list");
  expect(screenTexts(app).some((t) => /needs you · 2/i.test(t))).toBe(true);
  expect(screenTexts(app).some((t) => t.includes("rm -rf dist"))).toBe(true);
  await app.press("id:needs-you-item-perm-1 >> id:permission-option-opt-once");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("perm-1|opt-once")));
  expect(screenTexts(app).find((t) => t.includes("perm-1|opt-once"))).toBeTruthy();
  await app.press("id:perm-push-answered");
  await app.waitUntil(() => screenTexts(app).some((t) => /needs you · 1/i.test(t)));
  await app.press("id:perm-push-live");
  await app.waitUntil(() => screenTexts(app).some((t) => t.includes("curl example.com")));
  await app.press("id:perm-push-dup");
  await app.waitUntil(() => true);
  const titles = screenTexts(app).filter((t) => t.includes("rm -rf dist"));
  expect(titles.length).toBeLessThanOrEqual(2);
});

test("PermissionBar shows 1 of N for agent with several requests", async () => {
  const app = await openHarness("./tests/test-permissions.tsx", {
    width: 1200,
    height: 800,
  });
  await app.waitFor("id:needs-you-list");
  await app.press("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.waitFor("id:permission-bar-position");
  expect(screenTexts(app)).toContain("1 of 2");
});

test("in a narrow window the top bar count brings the list back from an agent", async () => {
  const app = await openHarness("./tests/test-permissions.tsx", {
    width: 800,
    height: 500,
  });
  await app.waitFor("id:needs-you-list");
  await app.press("id:workspace-agent-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa");
  await app.waitFor("id:needs-you-list", { state: "gone" });
  await app.press("id:perm-top-bar");
  await app.waitFor("id:needs-you-list");
  expect(screenTexts(app).some((t) => /needs you · 2/i.test(t))).toBe(true);
});
