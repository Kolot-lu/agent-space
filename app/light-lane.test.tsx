import { expect, test, type App } from "nsh/test";
import { bannerBodyText } from "./src/features/memory-guard/format";
import { countRunningHeavy, deriveGuardView } from "./src/features/memory-guard/state";
import { formatQueueReason } from "./src/features/commands/format";
import { openHarness, screenTexts } from "./harness";

const SIZE = { width: 1200, height: 900 };
const SWITCH = "id:resources-light-lane-switch";

function joined(app: App): string {
  return screenTexts(app).join("\n");
}

test("the switch for short checks is on and sends set_light_lane", async () => {
  const app = await openHarness("./tests/test-resources-personal.tsx", SIZE);
  await app.waitFor(SWITCH);
  expect(app.accessibility(SWITCH)?.checked).toBe("true");
  await app.press(SWITCH);
  await app.waitUntil(() => joined(app).includes('"type":"set_light_lane","enabled":false'));
  await app.waitUntil(() => app.accessibility(SWITCH)?.checked === "false");
});

test("an older daemon has no switch for short checks", async () => {
  const app = await openHarness("./tests/test-resources-old.tsx", SIZE);
  await app.waitFor("id:resources-heavy");
  await app.waitFor("id:resources-device");
  expect(app.layout("id:resources-light-lane")).toBeNull();
});

test("only a run beside a heavy command carries the badge, and the count says +1 short", async () => {
  const app = await openHarness("./tests/test-light-lane.tsx", SIZE);
  await app.waitFor("id:light-lane");
  expect(app.layout("id:commands-beside-short")).not.toBeNull();
  expect(app.layout("id:commands-beside-done-beside")).not.toBeNull();
  expect(app.layout("id:commands-beside-heavy")).toBeNull();
  expect(app.layout("id:commands-beside-done-alone")).toBeNull();
  expect(app.layout("id:light-lane-agent-beside")).not.toBeNull();
  expect(joined(app)).toContain("1 of 2 heavy slots in use +1 short");
});

test("a short command is not counted as heavy", () => {
  const run = { status: { type: "running" }, class: "build" };
  const runs = [run, { ...run, light_lane: true }] as unknown as Parameters<
    typeof countRunningHeavy
  >[0];
  expect(countRunningHeavy(runs)).toBe(1);
  const view = deriveGuardView(null, null, runs);
  expect([view.heavyRunning, view.lightRunning]).toEqual([1, 1]);
  expect(bannerBodyText(view)).toContain("1 heavy command is running +1 short.");
  const reason = { type: "heavy_cap", running: 2, cap: 2 } as const;
  expect(formatQueueReason(reason, 1)).toBe("2 of 2 heavy running +1 short");
  expect(formatQueueReason(reason)).toBe("2 of 2 heavy running");
});
