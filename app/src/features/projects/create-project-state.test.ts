import { expect, test } from "nsh/test";
import type { Project } from "../../generated";
import { createProjectSheetState } from "./create-project-state";
import type { CreateProjectApis } from "./new-project/create-sequence";
import { COORDINATOR_SETUP_MESSAGE_EDIT } from "./new-project/constants";
import {
  DEMO_PROJECT_ID,
  demoGitScan,
  demoProject,
  wait,
} from "./test-fixtures";

const PROJECT = demoProject();
const GIT_SCAN = demoGitScan();

test("applyFolder prefills name and maps the scan kind", async () => {
  const sheet = createProjectSheetState({
    inspectFolder: async () => GIT_SCAN,
    pickFolder: async () => "/tmp/demo",
  });
  sheet.openSheet();
  await sheet.applyFolder("/tmp/demo");
  expect(sheet.draftName()).toBe("demo");
  const phase = sheet.phase();
  expect(phase.kind).toBe("ready");
  expect(phase.kind === "ready" ? phase.scanKind : null).toBe("git");
});

test("browseFolder picks a path and inspects it", async () => {
  const sheet = createProjectSheetState({
    inspectFolder: async () => GIT_SCAN,
    pickFolder: async () => "/tmp/demo",
  });
  sheet.openSheet();
  await sheet.browseFolder();
  expect(sheet.phase().kind).toBe("ready");
  expect(sheet.draftName()).toBe("demo");
});

test("applyFolder keeps a user-edited name", async () => {
  const sheet = createProjectSheetState({
    inspectFolder: async (path) => ({
      ...GIT_SCAN,
      root: path,
      repos: [{ path, has_commits: true, default_branch: "main" }],
    }),
  });
  sheet.openSheet();
  await sheet.applyFolder("/tmp/first");
  sheet.setName("Custom");
  await sheet.applyFolder("/tmp/second");
  expect(sheet.draftName()).toBe("Custom");
});

test("submitCreate runs the sequence and calls onCreated with openFeed", async () => {
  const calls: string[] = [];
  const created: { project: Project | null; openFeed: boolean | undefined } = {
    project: null,
    openFeed: undefined,
  };
  const apis: CreateProjectApis = {
    createProject: async () => {
      calls.push("createProject");
      return PROJECT;
    },
    createFirstCommit: async () => {
      calls.push("createFirstCommit");
      return PROJECT;
    },
    setProjectIsolation: async () => {
      calls.push("setProjectIsolation");
      return { ...PROJECT, isolation: "worktrees" };
    },
    sendToCoordinator: async (_id, text) => {
      calls.push(`send:${text}`);
    },
  };
  const sheet = createProjectSheetState({
    apis,
    inspectFolder: async () => GIT_SCAN,
    onCreated: async (project, options) => {
      created.project = project;
      created.openFeed = options.openFeed;
    },
  });
  sheet.openSheet();
  await sheet.applyFolder("/tmp/demo");
  sheet.setCoordinatorSetup(true);
  await sheet.submitCreate();
  await wait(10);
  expect(sheet.sheetOpen()).toBe(false);
  expect(created.project?.id).toBe(DEMO_PROJECT_ID);
  expect(created.openFeed).toBe(true);
  expect(calls).toEqual([
    "createProject",
    "setProjectIsolation",
    `send:${COORDINATOR_SETUP_MESSAGE_EDIT}`,
  ]);
});

test("duplicate folder shows existing project and disables create", async () => {
  const opened: string[] = [];
  const sheet = createProjectSheetState({
    inspectFolder: async () => GIT_SCAN,
    existingProjects: () => [PROJECT],
    onOpenExisting: (project) => {
      opened.push(project.name);
    },
  });
  sheet.openSheet();
  await sheet.applyFolder("/tmp/demo/");
  expect(sheet.phase().kind).toBe("duplicate");
  expect(sheet.canSubmit()).toBe(false);
  expect(sheet.isDuplicate()).toBe(true);
  sheet.openExisting();
  expect(opened).toEqual(["demo"]);
  expect(sheet.sheetOpen()).toBe(false);
});

test("follow-up failure still closes and passes followUpError", async () => {
  let followUpError: string | undefined;
  const apis: CreateProjectApis = {
    createProject: async () => PROJECT,
    createFirstCommit: async () => PROJECT,
    setProjectIsolation: async () => {
      throw new Error("isolation failed");
    },
    sendToCoordinator: async () => undefined,
  };
  const sheet = createProjectSheetState({
    apis,
    inspectFolder: async () => GIT_SCAN,
    onCreated: async (_project, options) => {
      followUpError = options.followUpError;
    },
  });
  sheet.openSheet();
  await sheet.applyFolder("/tmp/demo");
  await sheet.submitCreate();
  await wait(10);
  expect(sheet.sheetOpen()).toBe(false);
  expect(followUpError).toBe("isolation failed");
});
