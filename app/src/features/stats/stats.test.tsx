import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import { STATS_COLUMNS, type StatsSortKey } from "./stats-copy";

const SHOP = "11111111-1111-4111-8111-111111111111";

async function openPage(entry = "./stats-harness-page.tsx") {
  const app = await open(entry, {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await app.waitFor("id:stats-settings");
  await app.waitFor("id:stats-table");
  return app;
}

function logOf(app: { texts: () => unknown[] }): string {
  return appTexts(app).join("\n");
}

async function pickShop(app: Awaited<ReturnType<typeof openPage>>): Promise<void> {
  await app.press("id:stats-project");
  await app.press(`id:stats-project-option-${SHOP}`);
  await app.waitFor("id:stats-hint-frontend");
}

test("rows show formatted durations, estimated mark and warn styling", async () => {
  const app = await openPage();
  const texts = logOf(app);
  expect(texts).toContain("Claude Code");
  expect(texts).toContain("31m / 1h 20m / 3h 05m");
  expect(texts).toContain("≈ 20m / — / —");
  expect(texts).toContain("61%");
  expect(app.shows("id:stats-pass-label-claude:haiku:tests")).toBe(true);
  expect(texts).toContain("2 finished tasks without token data are not shown.");
  expect(texts.includes("$")).toBe(false);
  expect(texts.toLowerCase().includes("cost")).toBe(false);
  expect(texts.toLowerCase().includes("tests green")).toBe(false);
});

test("window and project switches reload model stats", async () => {
  const app = await openPage();
  await app.press("id:stats-window-last7_days");
  await app.waitUntil(() => logOf(app).includes('"window":"last7_days"'));
  expect(logOf(app)).toContain('"type":"get_model_stats"');
  await pickShop(app);
  await app.waitUntil(() =>
    logOf(app).includes(`"project":"${SHOP}"`),
  );
});

test("hint banner appears only with a picked project", async () => {
  const app = await openPage();
  expect(app.shows("id:stats-hint-frontend")).toBe(false);
  await pickShop(app);
  const texts = logOf(app);
  expect(texts).toContain(
    "Cursor Agent (gpt-5) uses 50% fewer tokens per task for frontend with similar first-pass accept (76% vs 78%).",
  );
  expect(texts).toContain("Use for frontend");
});

test("Use for calls set role model then reloads", async () => {
  const app = await openPage();
  await pickShop(app);
  await app.press("id:stats-hint-use-frontend");
  await app.waitUntil(() => logOf(app).includes('"type":"set_role_model"'));
  const log = logOf(app);
  expect(log).toContain(`"project":"${SHOP}"`);
  expect(log).toContain('"role":"frontend"');
  expect(log).toContain('"provider":"cursor"');
  expect(log).toContain('"model":"gpt-5"');
  await app.waitUntil(() => !app.shows("id:stats-hint-frontend"));
});

test("apply error shows the banner primitive", async () => {
  const app = await openPage("./stats-harness-apply-error.tsx");
  await pickShop(app);
  await app.press("id:stats-hint-use-frontend");
  await app.waitFor("id:stats-error");
  expect(logOf(app)).toContain("role model rejected");
});

test("empty state when the window has no finished tasks", async () => {
  const app = await open("./stats-harness-empty.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await app.waitFor("id:stats-empty");
  expect(logOf(app)).toContain("No finished tasks in this window yet.");
});

test("nav shows Model stats and opens the page", async () => {
  const app = await open("./stats-harness-nav.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await app.waitFor("id:app-settings-nav-stats");
  expect(logOf(app)).toContain("Model stats");
  await app.press("id:app-settings-nav-stats");
  await app.waitFor("id:stats-settings");
});

test("each sortable column sorts both ways", async () => {
  const app = await openPage();
  for (const column of STATS_COLUMNS) {
    await assertSortBothWays(app, column.key);
  }
});

async function assertSortBothWays(
  app: Awaited<ReturnType<typeof openPage>>,
  key: StatsSortKey,
): Promise<void> {
  await app.press(`id:stats-sort-${key}`);
  await app.waitUntil(() => headerHas(app, key, "↓"));
  const down = rowOrder(app);
  await app.press(`id:stats-sort-${key}`);
  await app.waitUntil(() => headerHas(app, key, "↑"));
  const up = rowOrder(app);
  expect(down.length).toBe(6);
  expect(up.length).toBe(6);
  expect(down.join(",")).not.toBe(up.join(","));
}

function headerHas(
  app: { texts: () => unknown[] },
  key: StatsSortKey,
  marker: string,
): boolean {
  const column = STATS_COLUMNS.find((item) => item.key === key);
  const label = `${column?.label ?? ""} ${marker}`;
  return appTexts(app).some((line) => String(line) === label);
}

function rowOrder(app: { texts: () => unknown[] }): string[] {
  const texts = appTexts(app).map((line) => String(line));
  const start = texts.findIndex((line) => line.startsWith("Tokens / task"));
  const models = new Set(["opus", "sonnet", "gpt-5-codex", "gpt-5", "haiku"]);
  const order: string[] = [];
  for (const line of texts.slice(start + 1)) {
    if (models.has(line)) {
      order.push(line);
    }
  }
  return order;
}
