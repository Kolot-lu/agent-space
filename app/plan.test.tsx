import { expect, test } from "nsh/test";
import { open, type AccessibilityNode, type App } from "nsh/test";
import { PHASE_IDS } from "./tests/plan-sample";

function canvasLabel(app: App): string {
  return app.accessibility("id:plan-canvas")?.label ?? "";
}

function treeHas(app: App, title: string): boolean {
  const walk = (node: AccessibilityNode | null): boolean => {
    if (node == null) {
      return false;
    }
    if (node.name === title || node.label === title) {
      return true;
    }
    return node.children.some((child) => walk(child));
  };
  return walk(app.accessibility());
}

async function showMap(app: Awaited<ReturnType<typeof open>>) {
  await app.waitFor("id:plan-tabs-map");
  await app.press("id:plan-tabs-map");
}

test("empty plan shows the coordinator prompt", async () => {
  const app = await open("./tests/test-plan-empty.tsx", {
    width: 1280,
    height: 800,
  });
  await app.waitFor("id:plan-empty");
  await app.waitFor("Ask the coordinator to plan this project.");
  expect(app.count("id:plan-phase")).toBe(0);
  expect(app.count("id:plan-zoom")).toBe(0);
  expect(app.count("id:plan-fit")).toBe(0);
  expect(app.count("id:plan-root")).toBe(0);
  expect(app.texts()).toContain("Mind map");
});

test("loads the map at 100% and keeps nested features collapsed", async () => {
  const app = await open("./tests/test-plan-map.tsx", {
    width: 1440,
    height: 900,
  });
  await showMap(app);
  await app.waitFor("id:plan-canvas");
  await app.waitFor("id:plan-zoom");
  expect(app.texts()).toContain("100%");
  await app.waitUntil(() => canvasLabel(app).startsWith("Shop API"));
  await app.waitUntil(() => treeHas(app, "Session store"));
  expect(treeHas(app, "Token cache")).toBe(false);
});

test("clicking the canvas centre selects the focused root", async () => {
  const app = await open("./tests/test-plan-map.tsx", {
    width: 1440,
    height: 900,
  });
  await showMap(app);
  await app.waitFor("id:plan-canvas");
  await app.waitUntil(() => canvasLabel(app).startsWith("Shop API"));
  const canvas = app.layout("id:plan-canvas");
  expect(canvas).not.toBe(null);
  await app.press("id:plan-canvas", {
    position: { x: 32 + 110, y: (canvas?.height ?? 0) / 2 },
  });
  await app.waitFor("id:plan-node-panel");
  await app.waitFor("id:plan-node-title");
  expect(app.texts()).toContain("Shop API");
  expect(app.texts()).not.toContain("Code paths");
});

test("keyboard cursor moves and Enter opens the panel", async () => {
  const app = await open("./tests/test-plan-map.tsx", {
    width: 1440,
    height: 900,
  });
  await showMap(app);
  await app.waitFor("id:plan-canvas");
  await app.waitUntil(() => canvasLabel(app).startsWith("Shop API"));
  await app.keyboard.press("right");
  await app.waitUntil(() => canvasLabel(app).startsWith("Catalog"));
  await app.keyboard.press("down");
  await app.waitUntil(() => canvasLabel(app).startsWith("Orders,"));
  await app.keyboard.press("right");
  await app.waitUntil(() => canvasLabel(app).startsWith("Orders API"));
  await app.keyboard.press("enter");
  await app.waitFor("id:plan-node-panel");
  await app.waitFor("id:plan-node-title");
  expect(app.texts()).toContain("Orders API");
});

test("Space toggles collapse of the focused branch", async () => {
  const app = await open("./tests/test-plan-map.tsx", {
    width: 1440,
    height: 900,
  });
  await showMap(app);
  await app.waitFor("id:plan-canvas");
  await app.waitUntil(() => treeHas(app, "Listing & filters"));
  await app.waitUntil(() => canvasLabel(app).startsWith("Shop API"));
  await app.keyboard.press("right");
  await app.waitUntil(() => canvasLabel(app).startsWith("Catalog"));
  await app.keyboard.press("space");
  await app.waitUntil(() => !treeHas(app, "Listing & filters"));
});

test("phase filter keeps the map and marks a phase", async () => {
  const app = await open("./tests/test-plan-map.tsx", {
    width: 1440,
    height: 900,
  });
  await showMap(app);
  await app.waitFor("id:plan-phase");
  await app.press("id:plan-phase");
  await app.press(`id:plan-phase-option-${PHASE_IDS.orders}`);
  await app.waitUntil(() => treeHas(app, "Orders API"));
  await app.waitUntil(() => treeHas(app, "Catalog"));
  expect(app.texts()).toContain("2 · Orders & payments");
});

test("plan_changed keeps zoom and shows the live banner", async () => {
  const app = await open("./tests/test-plan-live.tsx", {
    width: 1440,
    height: 900,
  });
  await showMap(app);
  await app.waitFor("id:plan-canvas");
  await app.waitFor("id:plan-live-banner");
  await app.waitUntil(() => treeHas(app, "Dashboard"));
  await app.waitUntil(() => treeHas(app, "Orders table"));
  expect(app.texts()).toContain("100%");
});

test("New marks and the live banner hide after 10 seconds", async () => {
  const app = await open("./tests/test-plan-live-clock.tsx", {
    width: 1440,
    height: 900,
    clock: { time: Date.parse("2026-12-20T12:00:00Z") },
  });
  await showMap(app);
  await app.waitFor("id:plan-live-banner");
  const clock = app.clock;
  expect(clock).not.toBe(null);
  clock!.pause();
  await clock!.runFor(5_000);
  await app.waitFor("id:plan-live-banner");
  await clock!.runFor(6_000);
  await app.waitUntil(() => app.count("id:plan-live-banner") === 0);
});
