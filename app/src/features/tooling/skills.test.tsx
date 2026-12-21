import { expect, open, test } from "nsh/test";
import { appTexts } from "../questions/question-test-texts";
import {
  SKILL_FOLDER,
  SKILL_GIT_URL,
  SKILL_NAME_MISMATCH,
  SKILL_REQUEST_ID,
} from "./skills-fixtures";
import { commandLog } from "./tooling-test-log";

async function openSettings() {
  const app = await open("./skills-harness-settings.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:skills-screen");
  await app.waitFor("id:skills-row-rust-conventions");
  return app;
}

test("table renders folder, git and global rows", async () => {
  const app = await openSettings();
  expect(app.shows("id:skills-row-rust-conventions")).toBe(true);
  expect(app.shows("id:skills-row-ui-review")).toBe(true);
  expect(app.shows("id:skills-row-shared-notes")).toBe(true);
  expect(app.shows("id:skills-row-shared-notes-global")).toBe(true);
  expect(app.shows("id:skills-row-test-writing")).toBe(true);
  expect(appTexts(app).some((text) => text.includes("git · team/skills"))).toBe(true);
});

test("role edit calls setSkillRoles", async () => {
  const app = await openSettings();
  await app.press("id:skills-roles-rust-conventions-frontend");
  await app.waitUntil(() => commandLog(app).includes('"type":"set_skill_roles"'));
  expect(commandLog(app)).toContain('"name":"rust-conventions"');
});

test("remove asks to confirm", async () => {
  const app = await openSettings();
  await app.press("id:skills-row-rust-conventions-remove");
  await app.waitFor("id:skills-remove-dialog");
  expect(commandLog(app).includes('"type":"remove_skill"')).toBe(false);
  await app.press("id:skills-remove-confirm");
  await app.waitUntil(() => commandLog(app).includes('"type":"remove_skill"'));
});

test("refresh calls refreshSkill", async () => {
  const app = await openSettings();
  await app.press("id:skills-row-rust-conventions-refresh");
  await app.waitUntil(() => commandLog(app).includes('"type":"refresh_skill"'));
  expect(commandLog(app)).toContain('"name":"rust-conventions"');
});

test("From folder sends the folder input and global flag", async () => {
  const app = await openSettings();
  await app.press("id:skills-from-folder");
  await app.waitFor("id:skills-add-folder");
  await app.waitFor("id:skills-name");
  await app.press("id:skills-global");
  const log = await submitAdd(app);
  expect(log).toContain(`"path":"${SKILL_FOLDER}"`);
  expect(log).toContain('"name":"planning"');
  expect(log).toContain('"global":true');
});

test("From git sends the URL and optional ref", async () => {
  const app = await openSettings();
  await app.press("id:skills-from-git");
  await app.waitFor("id:skills-git-url");
  await app.type("id:skills-git-url", SKILL_GIT_URL);
  await app.type("id:skills-git-rev", "main");
  const log = await submitAdd(app);
  expect(log).toContain(`"url":"${SKILL_GIT_URL}"`);
  expect(log).toContain('"name":"skills"');
  expect(log).toContain('"rev":"main"');
  expect(log).toContain('"global":false');
});

test("an edited skill name is sent with the add", async () => {
  const app = await openSettings();
  await app.press("id:skills-from-git");
  await app.waitFor("id:skills-name");
  await app.type("id:skills-name", "team-notes");
  await app.type("id:skills-git-url", SKILL_GIT_URL);
  const log = await submitAdd(app);
  expect(log).toContain('"name":"team-notes"');
});

test("a service error shows inline", async () => {
  const app = await open("./skills-harness-git.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:skills-from-git");
  await app.press("id:skills-from-git");
  await app.waitFor("id:skills-name");
  await app.type("id:skills-name", "planning");
  await app.type("id:skills-git-url", SKILL_GIT_URL);
  await app.press("id:skills-add-submit");
  await app.waitFor("id:skills-add-error");
  expect(appTexts(app).some((text) => text.includes(SKILL_NAME_MISMATCH))).toBe(true);
});

test("pending AddSkill banner Approve and Reject call the changeset client", async () => {
  const app = await openSettings();
  await app.waitFor(`id:skills-request-${SKILL_REQUEST_ID}-approve`);
  await app.press(`id:skills-request-${SKILL_REQUEST_ID}-approve`);
  await app.waitUntil(() => commandLog(app).includes('"type":"approve_change"'));
  expect(commandLog(app)).toContain(SKILL_REQUEST_ID);
});

test("pending AddSkill banner Reject calls rejectChange", async () => {
  const app = await openSettings();
  await app.press(`id:skills-request-${SKILL_REQUEST_ID}-reject`);
  await app.waitUntil(() => commandLog(app).includes('"type":"reject_change"'));
});

async function submitAdd(app: Awaited<ReturnType<typeof openSettings>>): Promise<string> {
  await app.press("id:skills-add-submit");
  await app.waitUntil(() => commandLog(app).includes('"type":"add_skill"'));
  return commandLog(app);
}

test("nav shows the Skills section", async () => {
  const app = await open("./skills-harness-nav.tsx", {
    platform: "macos",
    width: 1100,
    height: 900,
  });
  await app.waitFor("id:project-settings-nav-skills");
  await app.press("id:project-settings-nav-skills");
  await app.waitFor("id:skills-screen");
});
