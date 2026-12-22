import { expect, open, test } from "nsh/test";
import { commandLog } from "../tooling/tooling-test-log";

async function openRepos(entry: string) {
  const app = await open(entry, {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:repositories-screen");
  return app;
}

test("repositories table shows two repos, status and roles", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  await app.waitFor("id:repositories-row-backend");
  expect(app.shows("id:repositories-row-frontend")).toBe(true);
  expect(app.shows("id:repositories-primary-backend")).toBe(true);
  expect(app.shows("id:repositories-status-backend")).toBe(true);
  expect(app.shows("id:repositories-cell-backend-backend")).toBe(true);
  expect(app.shows("id:repositories-add")).toBe(true);
  expect(app.shows("id:repositories-checks-backend")).toBe(true);
});

test("saving merge checks calls set_merge_checks", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  await app.waitFor("id:repositories-checks-save-backend");
  await app.press("id:repositories-checks-save-backend");
  await app.waitUntil(() =>
    commandLog(app).includes('"type":"set_merge_checks"'),
  );
});

test("invalid merge checks stay on the client", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  await app.waitFor("id:repositories-checks-add-frontend");
  await app.press("id:repositories-checks-add-frontend");
  await app.press("id:repositories-checks-save-frontend");
  await app.waitFor("id:repositories-checks-error-frontend");
});

test("empty repositories shows the empty state", async () => {
  const app = await openRepos("./shop-harness-repositories-empty.tsx");
  await app.waitFor("id:repositories-empty");
  expect(app.shows("id:repositories-table")).toBe(false);
});

test("repositories load error is shown", async () => {
  const app = await openRepos("./shop-harness-repositories-error.tsx");
  await app.waitFor("id:repositories-error");
});

test("add repository calls add_repo", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  await app.waitFor("id:repositories-add");
  await app.press("id:repositories-add");
  await app.waitUntil(() => commandLog(app).includes('"type":"add_repo"'));
});

test("remove asks to confirm and calls remove_repo", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  await app.waitFor("id:repositories-remove-frontend");
  await app.press("id:repositories-remove-frontend");
  await app.waitFor("id:repositories-remove-dialog");
  await app.press("id:repositories-remove-confirm");
  await app.waitUntil(() => commandLog(app).includes('"type":"remove_repo"'));
});

test("remove error names the checkout holder", async () => {
  const app = await openRepos("./shop-harness-repositories-remove-error.tsx");
  await app.waitFor("id:repositories-remove-frontend");
  await app.press("id:repositories-remove-frontend");
  await app.press("id:repositories-remove-confirm");
  await app.waitFor("id:repositories-action-error");
});

test("role cell toggles write access", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  await app.waitFor("id:repositories-cell-frontend-backend");
  await app.press("id:repositories-cell-frontend-backend");
  await app.waitUntil(() => commandLog(app).includes('"type":"set_repo_roles"'));
});

test("make primary calls set_primary_repo", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  await app.waitFor("id:repositories-make-primary-frontend");
  await app.press("id:repositories-make-primary-frontend");
  await app.waitUntil(() =>
    commandLog(app).includes('"type":"set_primary_repo"'),
  );
});

test("settings nav opens repositories and secrets", async () => {
  const app = await open("./shop-harness-nav.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:project-settings-nav-repositories");
  await app.press("id:project-settings-nav-repositories");
  await app.waitFor("id:repositories-screen");
  await app.press("id:project-settings-nav-secrets");
  await app.waitFor("id:secrets-screen");
});

test("a mapped repository shows the PR mode note beside its merge checks", async () => {
  const app = await openRepos("./shop-harness-repositories-pr.tsx");
  await app.waitFor("id:repositories-pr-mode-backend");
  expect(app.texts().join("\n")).toContain("PR mode: merge checks run on GitHub");
  expect(app.shows("id:repositories-pr-mode-frontend")).toBe(true);
});

test("without a forge connection there is no PR mode note", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  await app.waitFor("id:repositories-checks-backend");
  expect(app.shows("id:repositories-pr-mode-backend")).toBe(false);
});
