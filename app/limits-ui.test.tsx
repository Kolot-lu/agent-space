import { expect, open, test } from "nsh/test";

test("limit banner shows known reset copy and Resume now", async () => {
  const app = await open("./tests/test-limits-detail-known.tsx");
  await app.waitFor("id:agent-limit-banner");
  await app.waitFor("id:agent-limit-resume");
  await app.waitFor("id:workspace-detail-limit-detail");
  const texts = app.texts().join("\n");
  expect(texts).toContain("backend is waiting for the Claude limit");
  expect(texts).toContain("resumes at");
  expect(texts).toContain("Resume now");
  expect(texts).toContain("Waiting for limit");
  expect(texts).toContain("5-hour window");
});

test("limit banner shows checking again when reset is unknown", async () => {
  const app = await open("./tests/test-limits-detail-unknown.tsx");
  await app.waitFor("id:agent-limit-banner");
  const texts = app.texts().join("\n");
  expect(texts).toContain("checking again at");
  expect(texts).toContain("checking again");
});

test("Resume now shows daemon error inline in the banner", async () => {
  const app = await open("./tests/test-limits-detail-error.tsx");
  await app.waitFor("id:agent-limit-resume");
  await app.press("id:agent-limit-resume");
  await app.waitFor("id:agent-limit-resume-error");
  expect(app.texts().join("\n")).toContain("session could not be resumed");
});

test("top bar chip for one limit and none for zero", async () => {
  const one = await open("./tests/test-limits-topbar-one.tsx");
  await one.waitFor("id:top-bar-limit-claude");
  expect(one.texts().join("\n")).toContain("Claude limited until");

  const none = await open("./tests/test-limits-topbar-none.tsx");
  await none.waitFor("id:top-bar");
  expect(none.shows("id:top-bar-limits")).toBe(false);
});

test("top bar shows one chip per provider", async () => {
  const app = await open("./tests/test-limits-topbar-two.tsx");
  await app.waitFor("id:top-bar-limit-claude");
  await app.waitFor("id:top-bar-limit-cursor");
  expect(app.texts().join("\n")).toContain("Cursor limited until");
});

test("sidebar shows reset clock for a waiting_limit agent", async () => {
  const app = await open("./tests/test-limits-sidebar.tsx");
  await app.waitFor(
    "id:workspace-agent-cccccccc-cccc-4ccc-8ccc-cccccccccccc-unread",
  );
  const texts = app.texts().join("\n");
  expect(texts).toContain("backend");
  expect(texts).toMatch(/\d{2}:\d{2}/);
});
