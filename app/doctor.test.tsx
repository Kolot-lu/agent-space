import { expect, open, test } from "nsh/test";

test("doctor screen renders mocked providers and copyable fixes", async () => {
  const app = await open("./tests/test-doctor.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  const texts = app.texts().map((t) => String(t));
  expect(texts).toContain("Welcome to Kolot Agent Space");
  expect(texts).toContain("Doctor");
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
