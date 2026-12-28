import { expect, open, test } from "nsh/test";

async function openSheet(path: string) {
  const app = await open(path, {
    platform: "macos",
    width: 720,
    height: 900,
  });
  await app.waitFor("id:projects-create-sheet");
  return app;
}

test("empty sheet shows choose-folder copy", async () => {
  const app = await openSheet("./tests/test-create-sheet-empty.tsx");
  const texts = app.texts().map(String);
  expect(texts).toContain("New project");
  expect(texts).toContain("Choose a folder");
  expect(texts).toContain("Browse…");
  expect(
    texts.some((t) => t.includes("Nothing is changed until you create the project")),
  ).toBe(true);
});

test("git sheet shows repo help", async () => {
  const app = await openSheet("./tests/test-create-sheet-git.tsx");
  await app.waitFor("id:projects-create-scan-title");
  const texts = app.texts().map(String);
  expect(texts).toContain("git repository");
  expect(texts).toContain("Agents work on their own branches. You review and merge.");
  expect(texts).toContain("Let the coordinator set up this project");
  expect(texts).toContain("Create and open Feed");
});

test("multi sheet shows repos and count", async () => {
  const app = await openSheet("./tests/test-create-sheet-multi.tsx");
  await app.waitFor("id:projects-create-scan-title");
  const texts = app.texts().map(String);
  expect(texts.some((t) => t.includes("3 repositories"))).toBe(true);
  expect(texts).toContain("backend");
  expect(texts).toContain("frontend");
  expect(texts).toContain("ios");
  expect(texts).toContain("not a repository");
  expect(texts.some((t) => t.includes("One project, 3 repositories"))).toBe(true);
});

test("no-commits sheet offers Create first commit", async () => {
  const app = await openSheet("./tests/test-create-sheet-nocommits.tsx");
  await app.waitFor("id:projects-create-first-commit");
  const texts = app.texts().map(String);
  expect(texts).toContain(
    "This repository has no commits yet. Agents need one to branch from.",
  );
  expect(texts).toContain("Create first commit");
  await app.press("id:projects-create-first-commit");
  await app.waitFor("id:projects-create-first-commit-pending");
  expect(app.texts().map(String)).toContain("First commit will be created on main");
});

test("plain sheet shows in-place warning", async () => {
  const app = await openSheet("./tests/test-create-sheet-plain.tsx");
  await app.waitFor("id:projects-create-scan-help");
  const texts = app.texts().map(String);
  expect(texts).toContain("Plain folder");
  expect(
    texts.some((t) => t.includes("Keep it a plain folder: agents edit files in place")),
  ).toBe(true);
});

test("create submits the sequence and opens Feed", async () => {
  const app = await open("./tests/test-projects-create.tsx", {
    platform: "macos",
    width: 720,
    height: 900,
  });
  await app.waitFor("id:projects-create-scan-title");
  expect(app.texts().map(String)).toContain("demo-project");
  expect(app.texts().map(String)).toContain("Create and open Feed");
  await app.press("id:projects-create-submit");
  await app.waitUntil(() =>
    app.texts().map(String).some((t) => t.startsWith("created:") && t.includes("feed:true")),
  );
});

test("cancel picker does not create", async () => {
  const app = await open("./tests/test-projects-cancel.tsx", {
    platform: "macos",
    width: 1100,
    height: 720,
  });
  await app.press("id:projects-new");
  await app.waitFor("id:projects-create-sheet");
  await app.press("id:projects-create-browse");
  expect(app.shows("id:projects-create-choose")).toBe(true);
  expect(app.texts().map(String)).toContain("0");
});

const shows = (app: Awaited<ReturnType<typeof openSheet>>, text: string) =>
  app.texts().map(String).some((t) => t.includes(text));

test("a folder that takes a while to inspect fills the sheet when the scan arrives", async () => {
  const app = await openSheet("./tests/test-create-sheet-slow.tsx");
  await app.waitUntil(() => shows(app, "Inspecting folder…"));
  expect(app.layout("id:projects-create-scan-title")).toBe(null);
  await app.waitFor("id:projects-create-scan-title");
  expect(shows(app, "Inspecting folder…")).toBe(false);
  const texts = app.texts().map(String);
  expect(texts).toContain("/tmp/payments-gateway");
  expect(texts).toContain("git repository");
  expect(texts).toContain("Let the coordinator set up this project");
});

test("a slow inspection that fails replaces the spinner with the reason", async () => {
  const app = await openSheet("./tests/test-create-sheet-slow-error.tsx");
  await app.waitUntil(() => shows(app, "Inspecting folder…"));
  await app.waitFor("id:projects-create-scan-error");
  expect(shows(app, "Inspecting folder…")).toBe(false);
  expect(app.texts().map(String)).toContain("permission denied");
});

test("another scan of the folder replaces the one on screen", async () => {
  const app = await openSheet("./tests/test-create-sheet-rescan.tsx");
  await app.waitFor("id:projects-create-scan-title");
  await app.waitUntil(() => shows(app, "3 repositories"));
  expect(app.texts().map(String)).toContain("backend");
});
