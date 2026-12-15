import { expect, open, test } from "nsh/test";

function commandText(texts: readonly unknown[]): string {
  return texts.map((item) => String(item)).find((item) => item.startsWith("{")) ?? "";
}

function commandLog(texts: readonly unknown[]): string {
  const parts = texts
    .map((item) => String(item))
    .filter((item) => item.includes('"type":'));
  parts.sort((a, b) => b.length - a.length);
  return parts[0] ?? "";
}

async function openGeneral() {
  const app = await open("./tests/test-project-general.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:project-general-root");
  return app;
}

test("General is the default project settings page", async () => {
  const app = await openGeneral();
  expect(app.shows("id:project-general-title")).toBe(true);
  expect(app.texts().map(String)).toContain("General");
  expect(app.shows("id:project-agents-root")).toBe(false);
});

test("nav switches between General and Agents & roles", async () => {
  const app = await openGeneral();
  await app.press("id:project-settings-nav-agents");
  await app.waitFor("id:project-agents-root");
  expect(app.shows("id:project-general-root")).toBe(false);
  await app.press("id:project-settings-nav-general");
  await app.waitFor("id:project-general-root");
  expect(app.shows("id:project-agents-root")).toBe(false);
});

test("saving the name sends update_project", async () => {
  const app = await openGeneral();
  await app.clear("id:project-general-name");
  await app.type("id:project-general-name", "shop");
  await app.keyboard.press("tab");
  await app.waitUntil(() =>
    commandLog(app.texts()).includes('"type":"update_project"') &&
    commandLog(app.texts()).includes('"name":"shop"'),
  );
});

test("autosave shows Saved after a name change", async () => {
  const app = await openGeneral();
  await app.clear("id:project-general-name");
  await app.type("id:project-general-name", "shop");
  await app.waitFor("id:project-general-save-saved");
  expect(app.texts().map(String)).toContain("Saved");
});

test("a daemon name error shows inline", async () => {
  const app = await openGeneral();
  await app.press("id:general-fail-next");
  await app.clear("id:project-general-name");
  await app.type("id:project-general-name", "bad");
  await app.keyboard.press("tab");
  await app.waitFor("id:project-general-name-error");
  expect(app.texts().map(String)).toContain("name is invalid");
  await app.waitFor("id:project-general-save-error");
});

test("description save clears with null and counts characters", async () => {
  const app = await openGeneral();
  expect(app.texts().map(String)).toContain("19 / 140");
  await app.clear("id:project-general-description");
  await app.keyboard.press("tab");
  await app.waitUntil(() =>
    commandLog(app.texts()).includes('"type":"update_project"') &&
    commandLog(app.texts()).includes('"description":null'),
  );
});

test("monogram mode sends update_project with monogram icon", async () => {
  const app = await openGeneral();
  await app.press("id:project-general-icon-mode-monogram");
  await app.waitUntil(() =>
    commandLog(app.texts()).includes('"kind":"monogram"'),
  );
});

test("emoji color swatch saves emoji icon", async () => {
  const app = await openGeneral();
  await app.press("id:project-general-color-blue");
  await app.waitUntil(() => {
    const sent = commandLog(app.texts());
    return (
      sent.includes('"kind":"emoji"') &&
      sent.includes('"color":"blue"') &&
      sent.includes("🛒")
    );
  });
});

test("upload image sends set_project_icon_image", async () => {
  const app = await openGeneral();
  expect(app.texts().map(String)).toContain("picks:0");
  await app.press("id:project-general-icon-mode-upload");
  await app.waitUntil(() =>
    app.texts().map(String).some((item) => item.includes("picks:1")),
  );
  await app.waitUntil(() =>
    commandLog(app.texts()).includes('"type":"set_project_icon_image"') &&
    commandLog(app.texts()).includes("/tmp/icon.png"),
  );
});

test("coordinator switch toggles set_project_coordinator_edits", async () => {
  const app = await openGeneral();
  await app.press("id:project-general-coordinator-switch");
  await app.waitUntil(() => {
    const sent = commandLog(app.texts());
    return (
      sent.includes('"type":"set_project_coordinator_edits"') &&
      sent.includes('"enabled":false')
    );
  });
});

test("coordinator event marks fields and Undo sends undo_project_identity", async () => {
  const app = await openGeneral();
  await app.press("id:general-fire-coordinator");
  await app.waitFor("id:project-general-name-coordinator");
  expect(app.shows("id:project-general-description-coordinator")).toBe(true);
  expect(app.shows("id:project-general-icon-coordinator")).toBe(true);
  await app.press("id:project-general-name-coordinator-undo");
  await app.waitUntil(() =>
    commandLog(app.texts()).includes('"type":"undo_project_identity"'),
  );
  await app.waitFor("id:project-general-restored");
});

test("Remove project opens a confirmation sheet and Cancel closes it", async () => {
  const app = await openGeneral();
  expect(app.shows("id:remove-project-section")).toBe(true);
  await app.press("id:remove-project-open");
  await app.waitFor("id:remove-project-sheet");
  const texts = app.texts().map(String);
  expect(texts.some((item) => item.includes("Remove “shop-api”?"))).toBe(true);
  expect(
    texts.some((item) =>
      item.includes("Nothing in") && item.includes("is changed or deleted"),
    ),
  ).toBe(true);
  await app.press("id:remove-project-cancel");
  await app.waitUntil(() => app.shows("id:remove-project-sheet") === false);
});
