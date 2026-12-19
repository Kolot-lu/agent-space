import { expect, test } from "nsh/test";
import {
  runCreateSequence,
  type CreateProjectApis,
  type CreateSequenceInput,
} from "./create-sequence";
import {
  COORDINATOR_SETUP_MESSAGE_ASK,
  COORDINATOR_SETUP_MESSAGE_EDIT,
} from "./constants";
import {
  DEMO_PROJECT_ID as PROJECT_ID,
  DEMO_REPO_ID as REPO_ID,
  demoGitScan,
  demoProject as baseProject,
} from "../test-fixtures";

function noCommitsScan() {
  return demoGitScan({
    repos: [{ path: "/tmp/demo", has_commits: false, default_branch: "main" }],
  });
}

function plainScan() {
  return demoGitScan({
    root_is_repo: false,
    repos: [],
  });
}

function gitScan() {
  return demoGitScan();
}

function demoInput(
  overrides: Partial<CreateSequenceInput> = {},
): CreateSequenceInput {
  return {
    name: "demo",
    path: "/tmp/demo",
    description: "",
    scan: gitScan(),
    createFirstCommitChosen: false,
    openFeed: false,
    ...overrides,
  };
}

function recordingApis(handlers: Partial<CreateProjectApis> = {}): {
  apis: CreateProjectApis;
  calls: string[];
} {
  const calls: string[] = [];
  const project = baseProject();
  const apis: CreateProjectApis = {
    createProject: async (input) => {
      calls.push(`createProject:${input.name}:${input.description ?? ""}`);
      return handlers.createProject
        ? handlers.createProject(input)
        : { ...project, name: input.name, description: input.description };
    },
    createFirstCommit: async (id, repo) => {
      calls.push(`createFirstCommit:${id}:${repo}`);
      if (handlers.createFirstCommit) {
        return handlers.createFirstCommit(id, repo);
      }
      return project;
    },
    setProjectIsolation: async (id, isolation) => {
      calls.push(`setProjectIsolation:${id}:${isolation}`);
      if (handlers.setProjectIsolation) {
        return handlers.setProjectIsolation(id, isolation);
      }
      return { ...project, isolation };
    },
    sendToCoordinator: async (id, text) => {
      calls.push(`sendToCoordinator:${id}:${text}`);
      if (handlers.sendToCoordinator) {
        await handlers.sendToCoordinator(id, text);
      }
    },
  };
  return { apis, calls };
}

test("git create sets worktrees and sends the setup message when openFeed", async () => {
  const { apis, calls } = recordingApis();
  const result = await runCreateSequence(apis, {
    name: "demo",
    path: "/tmp/demo",
    description: "Orders API",
    scan: gitScan(),
    createFirstCommitChosen: false,
    openFeed: true,
  });
  expect(result.followUpError).toBe(undefined);
  expect(result.openFeed).toBe(true);
  expect(calls).toEqual([
    "createProject:demo:Orders API",
    `setProjectIsolation:${PROJECT_ID}:worktrees`,
    `sendToCoordinator:${PROJECT_ID}:${COORDINATOR_SETUP_MESSAGE_EDIT}`,
  ]);
  expect(result.calls).toEqual([
    "createProject",
    "setProjectIsolation",
    "sendToCoordinator",
  ]);
});

test("openFeed with identity edit off sends the ask-before-change setup", async () => {
  const { apis, calls } = recordingApis({
    createProject: async (input) =>
      baseProject({
        name: input.name,
        description: input.description,
        coordinator_can_edit_identity: false,
      }),
  });
  await runCreateSequence(apis, {
    name: "demo",
    path: "/tmp/demo",
    description: "",
    scan: plainScan(),
    createFirstCommitChosen: false,
    openFeed: true,
  });
  expect(calls).toEqual([
    "createProject:demo:",
    `sendToCoordinator:${PROJECT_ID}:${COORDINATOR_SETUP_MESSAGE_ASK}`,
  ]);
});

test("plain create skips isolation and coordinator when openFeed is false", async () => {
  const { apis, calls } = recordingApis();
  const result = await runCreateSequence(
    apis,
    demoInput({ scan: plainScan() }),
  );
  expect(result.followUpError).toBe(undefined);
  expect(calls).toEqual(["createProject:demo:"]);
  expect(result.calls).toEqual(["createProject"]);
});

test("no-commits with choice runs createFirstCommit then worktrees", async () => {
  const { apis, calls } = recordingApis();
  const result = await runCreateSequence(
    apis,
    demoInput({ scan: noCommitsScan(), createFirstCommitChosen: true }),
  );
  expect(result.followUpError).toBe(undefined);
  expect(calls).toEqual([
    "createProject:demo:",
    `createFirstCommit:${PROJECT_ID}:${REPO_ID}`,
    `setProjectIsolation:${PROJECT_ID}:worktrees`,
  ]);
});

test("follow-up failure returns the project and followUpError", async () => {
  const { apis } = recordingApis({
    setProjectIsolation: async () => {
      throw new Error("isolation failed");
    },
  });
  const result = await runCreateSequence(apis, {
    name: "demo",
    path: "/tmp/demo",
    description: "",
    scan: gitScan(),
    createFirstCommitChosen: false,
    openFeed: true,
  });
  expect(result.project.id).toBe(PROJECT_ID);
  expect(result.followUpError).toBe("isolation failed");
  expect(result.calls).toEqual(["createProject"]);
});

test("createFirstCommit failure stops before isolation", async () => {
  const { apis, calls } = recordingApis({
    createFirstCommit: async () => {
      throw new Error("commit failed");
    },
  });
  const result = await runCreateSequence(apis, {
    name: "demo",
    path: "/tmp/demo",
    description: "",
    scan: noCommitsScan(),
    createFirstCommitChosen: true,
    openFeed: true,
  });
  expect(result.followUpError).toBe("commit failed");
  expect(calls).toEqual([
    "createProject:demo:",
    `createFirstCommit:${PROJECT_ID}:${REPO_ID}`,
  ]);
  expect(result.calls).toEqual(["createProject"]);
});
