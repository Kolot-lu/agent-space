import { expect, open, test } from "nsh/test";

test("projects list renders mocked names, paths and open state", async () => {
  const app = await open("./tests/test-projects.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("Projects");
  expect(texts).toContain("shop-api");
  expect(texts).toContain("/Users/demo/shop-api");
  expect(texts).toContain("landing");
  expect(texts).toContain("/Users/demo/landing");
  expect(texts).toContain("kas");
  expect(texts).toContain("/Users/demo/kas");
  expect(texts.some((t) => t.includes("3 project"))).toBe(true);
  expect(texts).toContain("Open");

  await app.press("id:projects-row-22222222-2222-4222-8222-222222222222");
  expect(app.texts().map((t) => String(t))).toContain("landing");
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

test("create calls picker then CreateProject", async () => {
  const app = await open("./tests/test-projects-create.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.press("id:projects-new");
  expect(app.texts().map((t) => String(t))).toContain("New project");

  await app.press("id:projects-create-browse");
  // Input values are not always in texts(); pick-log proves the injected picker ran.
  expect(app.texts().map((t) => String(t))).toContain("1");

  await app.press("id:projects-create-submit");
  expect(app.texts().map((t) => String(t))).toContain("demo-project|/tmp/demo-project");
});

test("cancel picker does not create", async () => {
  const app = await open("./tests/test-projects-cancel.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.press("id:projects-new");
  await app.press("id:projects-create-browse");
  await app.press("id:projects-create-submit");
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("Name and folder are required.");
  expect(texts).toContain("0");
});
