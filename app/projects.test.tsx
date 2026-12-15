import { expect, open, test } from "nsh/test";

test("projects table shows name and description", async () => {
  const app = await open("./tests/test-projects.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("Projects");
  expect(texts).toContain("shop-api");
  expect(texts).toContain("Orders, payments and inventory API for the web shop.");
  expect(texts).toContain("landing");
  expect(texts).toContain("agent-space");
  expect(texts).toContain("/Users/demo/shop-api");
  expect(texts.some((t) => t.includes("3 project"))).toBe(true);
  expect(texts).toContain("Open");
  expect(texts).toContain("Worktrees");
  expect(texts).toContain("In place");

  await app.press("id:projects-row-22222222-2222-4222-8222-222222222222");
  expect(app.texts().map((t) => String(t))).toContain("landing");
});

test("projects layout toggle switches table to grid with the same projects", async () => {
  const app = await open("./tests/test-projects.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  expect(app.shows("id:projects-table")).toBe(true);
  await app.press("id:projects-layout-grid");
  expect(app.shows("id:projects-grid")).toBe(true);
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("shop-api");
  expect(texts).toContain("landing");
  expect(texts).toContain("agent-space");
  expect(texts).toContain("Orders, payments and inventory API for the web shop.");
  await app.press("id:projects-layout-table");
  expect(app.shows("id:projects-table")).toBe(true);
});

test("projects empty state offers new project", async () => {
  const app = await open("./tests/test-projects-empty.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("No projects yet");
  expect(texts).toContain("0 projects");
});

test("ProjectIcon renders monogram, emoji and image fallback", async () => {
  const app = await open("./tests/test-project-icon.tsx", {
    platform: "macos",
    width: 480,
    height: 320,
  });
  expect(app.shows("id:icon-monogram")).toBe(true);
  expect(app.shows("id:icon-emoji")).toBe(true);
  expect(app.shows("id:icon-image-fallback")).toBe(true);
  expect(app.shows("id:icon-image")).toBe(true);
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("A");
  expect(texts).toContain("🛒");
  expect(texts).toContain("L");
});
