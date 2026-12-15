import { expect, open, test } from "nsh/test";

test("doctor screen renders mocked providers and copyable fixes", async () => {
  const app = await open("./tests/test-doctor.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("Welcome to Kolot Agent Space");
  expect(texts).toContain("Providers");
  expect(texts).toContain("Claude Code");
  expect(texts).toContain("claude");
  expect(texts).toContain("codex login");
  expect(texts).toContain("npm install -g @google/gemini-cli");
  expect(texts).toContain("git");
  expect(texts.some((t) => t.includes("providers ready"))).toBe(true);
  expect(texts).toContain("git found");

  await app.press("id:doctor-provider-codex-copy");
  expect(app.clipboard()).toBe("codex login");
  expect(app.texts().map((t) => String(t))).toContain("Copied");
});

test("doctor report renders after start without pressing Re-check", async () => {
  const app = await open("./tests/test-doctor-autoload.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.waitFor("id:providers-root");
  await app.press("id:providers-developer-details");
  await app.waitFor("id:doctor-table-header");
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("claude");
  expect(texts).toContain("git found");
  expect(app.shows("id:doctor-empty")).toBe(false);
  expect(texts.some((t) => t.includes("Checking this machine"))).toBe(false);
  expect(texts.some((t) => t.includes("We checked this machine"))).toBe(true);
});

test("doctor empty state when daemon unreachable", async () => {
  const app = await open("./tests/test-doctor-error.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("Daemon unreachable");
  expect(texts).toContain("connection refused");
});
