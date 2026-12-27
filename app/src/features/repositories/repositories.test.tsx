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

test("matrix cells show Write, Read and None from roles and readers", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  await app.waitFor("id:repositories-cell-coordinator-backend");
  expect(app.texts().join("\n")).toContain("Pick Write, Read or None for each role");
  expect(app.shows("id:repositories-matrix-note")).toBe(false);
  expect(app.shows("id:repositories-reader-backend-coordinator")).toBe(true);
});

test("role cell dropdown sets Read, None and Write with set_repo_access", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  const cell = "id:repositories-cell-backend-backend";
  await app.waitFor(cell);
  const steps = ["read", "none", "write"];
  for (const [index, access] of steps.entries()) {
    await app.press(cell);
    await app.waitFor(`${cell}-option-${access}`);
    await app.press(`${cell}-option-${access}`);
    await app.waitUntil(() => commandLog(app).split('"type":"set_repo_access"').length === index + 2);
    expect(commandLog(app)).toContain(`"access":"${access}"`);
    await app.waitUntil(
      () => app.shows("id:repositories-reader-backend-backend") === (access === "read"),
    );
  }
  expect(commandLog(app)).toContain('"role":"backend"');
  expect(commandLog(app)).not.toContain('"type":"set_repo_roles"');
});

test("picking the current access sends nothing", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  const cell = "id:repositories-cell-backend-backend";
  await app.waitFor(cell);
  await app.press(cell);
  await app.waitFor(`${cell}-option-write`);
  await app.press(`${cell}-option-write`);
  expect(commandLog(app)).not.toContain('"type":"set_repo_access"');
});

test("a failed access change leaves the cell and shows the error", async () => {
  const app = await openRepos("./shop-harness-repositories-access-error.tsx");
  await app.waitFor("id:repositories-cell-backend-backend");
  await app.press("id:repositories-cell-backend-backend");
  await app.waitFor("id:repositories-cell-backend-backend-option-read");
  await app.press("id:repositories-cell-backend-backend-option-read");
  await app.waitFor("id:repositories-action-error");
  expect(app.shows("id:repositories-reader-backend-backend")).toBe(false);
  expect(commandLog(app)).toContain('"type":"set_repo_access"');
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

test("cells with no choice show the default the role gets", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  await app.waitFor("id:repositories-cell-reviewer-backend");
  const texts = app.texts().join("\n");
  expect(texts).toContain("Default (Write)");
  expect(texts).toContain("Default (None)");
});

test("choosing Write over the default is a real choice", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  const cell = "id:repositories-cell-reviewer-backend";
  await app.waitFor(cell);
  await app.press(cell);
  await app.waitFor(`${cell}-option-write`);
  await app.press(`${cell}-option-write`);
  await app.waitUntil(() => commandLog(app).includes('"type":"set_repo_access"'));
  await app.waitUntil(() => !app.texts().join("\n").includes("Default (Write)"));
  await app.press(cell);
  await app.waitFor(`${cell}-option-default`);
});

test("picking the default after a choice sends reset_repo_access and shows the default", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  const cell = "id:repositories-cell-backend-backend";
  await app.waitFor(cell);
  await app.press(cell);
  await app.waitFor(`${cell}-option-read`);
  await app.press(`${cell}-option-read`);
  await app.waitFor("id:repositories-reader-backend-backend");
  await app.press(cell);
  await app.waitFor(`${cell}-option-default`);
  await app.press(`${cell}-option-default`);
  await app.waitUntil(() => commandLog(app).includes('"type":"reset_repo_access"'));
  await app.waitUntil(() => !app.shows("id:repositories-reader-backend-backend"));
  expect(app.texts().join("\n")).toContain("Default (Write)");
});

test("a failed reset keeps the choice and shows the error", async () => {
  const app = await openRepos("./shop-harness-repositories-access-error.tsx");
  const cell = "id:repositories-cell-coordinator-backend";
  await app.waitFor(cell);
  expect(app.shows("id:repositories-reader-backend-coordinator")).toBe(true);
  await app.press(cell);
  await app.waitFor(`${cell}-option-default`);
  await app.press(`${cell}-option-default`);
  await app.waitFor("id:repositories-action-error");
  expect(commandLog(app)).toContain('"type":"reset_repo_access"');
  expect(app.shows("id:repositories-reader-backend-coordinator")).toBe(true);
});

test("a change for a role with open agents says when it applies", async () => {
  const app = await openRepos("./shop-harness-repositories.tsx");
  const cell = "id:repositories-cell-backend-backend";
  await app.waitFor(cell);
  await app.press(cell);
  await app.waitFor(`${cell}-option-read`);
  await app.press(`${cell}-option-read`);
  await app.waitFor("id:repositories-matrix-note");
  expect(app.texts().join("\n")).toContain(
    "Open backend agents get the change the next time they start.",
  );
});
