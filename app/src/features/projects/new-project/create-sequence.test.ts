import { expect, test } from "nsh/test";
import type { FolderScan, Project } from "../../../generated";
import {
  runCreateSequence,
  type CreateProjectApis,
} from "./create-sequence";
import {
  COORDINATOR_SETUP_MESSAGE_ASK,
  COORDINATOR_SETUP_MESSAGE_EDIT,
} from "./constants";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";
const REPO_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

function baseProject(overrides: Partial<Project> = {}): Project {
  return {
    id: PROJECT_ID,
    name: "demo",
    created_at: 1,
    root: "/tmp/demo",
    icon: { kind: "monogram" },
    isolation: "in_place",
    coordinator_can_edit_identity: true,
    repos: [
      {
        id: REPO_ID,
        name: "demo",
        path: "/tmp/demo",
        default_branch: "main",
      },
    ],
    ...overrides,
  };
}

function gitScan(): FolderScan {
  return {
    root: "/tmp/demo",
    root_is_repo: true,
    repos: [{ path: "/tmp/demo", has_commits: true, default_branch: "main" }],
    has_other_files: false,
  };
}

function noCommitsScan(): FolderScan {
  return {
    root: "/tmp/demo",
    root_is_repo: true,
    repos: [{ path: "/tmp/demo", has_commits: false, default_branch: "main" }],
    has_other_files: false,
  };
}

function plainScan(): FolderScan {
  return {
    root: "/tmp/demo",
    root_is_repo: false,
    repos: [],
    has_other_files: false,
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
  const result = await runCreateSequence(apis, {
    name: "demo",
    path: "/tmp/demo",
    description: "",
    scan: plainScan(),
    createFirstCommitChosen: false,
    openFeed: false,
  });
  expect(result.followUpError).toBe(undefined);
  expect(calls).toEqual(["createProject:demo:"]);
  expect(result.calls).toEqual(["createProject"]);
});

test("no-commits with choice runs createFirstCommit then worktrees", async () => {
  const { apis, calls } = recordingApis();
  const result = await runCreateSequence(apis, {
    name: "demo",
    path: "/tmp/demo",
    description: "",
    scan: noCommitsScan(),
    createFirstCommitChosen: true,
    openFeed: false,
  });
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
