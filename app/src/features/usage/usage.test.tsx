import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";

async function openPage() {
  const app = await open("./usage-harness-page.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await app.waitFor("id:usage-settings");
  await app.waitFor("id:usage-total-today");
  return app;
}

function logOf(app: { texts: () => unknown[] }): string {
  return appTexts(app).join("\n");
}

test("totals, budgets from level, and no cost copy", async () => {
  const app = await openPage();
  const texts = logOf(app);
  expect(texts).toContain("1.1M tokens");
  expect(texts).toContain("6.4M tokens");
  expect(app.shows("id:usage-budget-banner")).toBe(true);
  expect(texts).toContain("42%");
  expect(texts).toContain("82%");
  expect(texts).toContain("104%");
  expect(texts).toContain("Its agents are paused until you raise the budget");
  expect(app.shows("id:usage-budget-value-00000000-0000-0000-0000-0000000000b2")).toBe(
    true,
  );
  expect(texts.includes("$")).toBe(false);
  expect(texts.toLowerCase().includes("cost")).toBe(false);
});

test("Exceeded banner wins over Warning", async () => {
  const app = await openPage();
  const texts = logOf(app);
  expect(texts).toContain(
    "All projects is at 104% of its per week budget. Its agents are paused until you raise the budget or the period resets.",
  );
  expect(texts).not.toContain("landing is at 82%");
});

test("role table lists higher token rows first", async () => {
  const app = await openPage();
  const texts = appTexts(app);
  const frontend = texts.findIndex((line) => String(line) === "frontend");
  const coordinator = texts.findIndex((line) => String(line) === "coordinator");
  expect(frontend).toBeGreaterThan(-1);
  expect(coordinator).toBeGreaterThan(frontend);
});

test("Edit opens the editor with values", async () => {
  const app = await openPage();
  await app.press("id:usage-budget-edit-00000000-0000-0000-0000-0000000000b2");
  await app.waitFor("id:usage-editor");
  expect(app.value("id:usage-editor-max")).toBe("5000000");
});

test("max tokens ≤ 0 shows an inline error and does not save", async () => {
  const app = await openPage();
  await app.press("id:usage-budget-add");
  await app.waitFor("id:usage-editor");
  await app.type("id:usage-editor-max", "0");
  await app.press("id:usage-editor-save");
  await app.waitFor("id:usage-editor-max-error");
  expect(logOf(app)).toContain("must be greater than 0");
  expect(logOf(app)).not.toContain('"type":"save_budget"');
});

test("Save sends BudgetInputDto for each scope kind", async () => {
  await saveScope("all_projects", {});
  await saveScope("project", { project: true });
  await saveScope("role", { project: true, role: true });
  await saveScope("task", { task: true });
});

test("Delete asks to confirm then calls deleteBudget", async () => {
  const app = await openPage();
  await app.press("id:usage-budget-delete-00000000-0000-0000-0000-0000000000b1");
  await app.waitFor("id:usage-delete-dialog");
  expect(logOf(app)).not.toContain('"type":"delete_budget"');
  await app.press("id:usage-delete-confirm");
  await app.waitUntil(() => logOf(app).includes('"type":"delete_budget"'));
});

test("group and window switches reload the summary", async () => {
  const app = await openPage();
  await app.press("id:usage-group-task");
  await app.waitUntil(() =>
    logOf(app).includes('"group":"task"'),
  );
  await app.press("id:usage-window");
  await app.press("id:usage-window-option-today");
  await app.waitUntil(() =>
    logOf(app).includes('"window":"today"'),
  );
});

test("empty table state", async () => {
  const app = await open("./usage-harness-empty.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await app.waitFor("id:usage-table-empty");
  expect(logOf(app)).toContain("No token usage recorded yet.");
});

async function openUsagePopover(entry: string) {
  const app = await open(entry, {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await app.waitFor("id:top-bar-usage");
  await app.press("id:top-bar-usage");
  await app.waitFor("id:top-bar-usage-today");
  return app;
}

test("top bar gets Today N tokens from the usage session", async () => {
  const app = await openUsagePopover("./usage-harness-popover.tsx");
  expect(logOf(app)).toContain("Today 1.1M tokens");
  await app.waitFor("id:top-bar-usage-kept-out");
  expect(logOf(app)).toContain("Kept out of context last 7 days:");
});

test("top bar lists only connected providers", async () => {
  const app = await openUsagePopover("./usage-harness-popover.tsx");
  expect(app.shows("id:top-bar-usage-provider-claude")).toBe(true);
  expect(app.shows("id:top-bar-usage-provider-opencode")).toBe(false);
  expect(logOf(app)).not.toContain("opencode");
});

test("top bar hides kept-out when raw bytes are 0", async () => {
  const app = await openUsagePopover("./usage-harness-popover-empty.tsx");
  expect(app.shows("id:top-bar-usage-kept-out")).toBe(false);
});

test("nav shows Usage & limits and opens the page", async () => {
  const app = await open("./usage-harness-nav.tsx", {
    platform: "macos",
    width: 1440,
    height: 900,
  });
  await app.waitFor("id:app-settings-nav-usage");
  expect(logOf(app)).toContain("Usage & limits");
  await app.press("id:app-settings-nav-usage");
  await app.waitFor("id:usage-settings");
});

async function saveScope(
  kind: "all_projects" | "project" | "role" | "task",
  extra: { project?: boolean; role?: boolean; task?: boolean },
): Promise<void> {
  const app = await openPage();
  await app.press("id:usage-budget-add");
  await app.waitFor("id:usage-editor");
  if (kind !== "all_projects") {
    await app.press("id:usage-editor-scope");
    await app.press(`id:usage-editor-scope-option-${kind}`);
  }
  if (extra.project === true) {
    await app.press("id:usage-editor-project");
    await app.press(
      "id:usage-editor-project-option-11111111-1111-4111-8111-111111111111",
    );
  }
  if (extra.role === true) {
    await app.waitFor("id:usage-editor-role");
    await app.press("id:usage-editor-role");
    await app.press("id:usage-editor-role-option-backend");
  }
  if (extra.task === true) {
    await app.press("id:usage-editor-task");
    await app.press(
      "id:usage-editor-task-option-33333333-3333-4333-8333-333333333333",
    );
  }
  await app.type("id:usage-editor-max", "1200");
  await app.press("id:usage-editor-save");
  await app.waitUntil(() => logOf(app).includes('"type":"save_budget"'));
  expect(logOf(app)).toContain(`"kind":"${kind}"`);
}
