import { expect, test } from "nsh/test";
import type { FolderScan, Project } from "../../generated";
import { createProjectSheetState } from "./create-project-state";
import type { CreateProjectApis } from "./new-project/create-sequence";
import { COORDINATOR_SETUP_MESSAGE_EDIT } from "./new-project/constants";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";
const REPO_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

const PROJECT: Project = {
  id: PROJECT_ID,
  name: "demo",
  created_at: 1,
  root: "/tmp/demo",
  icon: { kind: "monogram" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [
    { id: REPO_ID, name: "demo", path: "/tmp/demo", default_branch: "main" },
  ],
};

const GIT_SCAN: FolderScan = {
  root: "/tmp/demo",
  root_is_repo: true,
  repos: [{ path: "/tmp/demo", has_commits: true, default_branch: "main" }],
  has_other_files: false,
};

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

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
  expect(created.project?.id).toBe(PROJECT_ID);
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
