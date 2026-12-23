import { expect, test } from "nsh/test";
import type { Agent, MergeEntryDto, ProjectRepo, Task } from "../../generated";
import { taskRepoIds, waitingReviewTasks } from "./tasks-queue-wait";

const BACKEND: ProjectRepo = {
  id: "repo-backend",
  name: "backend",
  path: "/tmp/backend",
  default_branch: "main",
  merge_checks: [{ name: "fmt", argv: ["cargo", "fmt"] }],
  roles: ["backend"],
  primary: true,
};

const FRONTEND: ProjectRepo = {
  id: "repo-frontend",
  name: "frontend",
  path: "/tmp/frontend",
  default_branch: "main",
  merge_checks: [{ name: "fmt", argv: ["cargo", "fmt"] }],
  roles: ["frontend"],
};

const BARE: ProjectRepo = {
  id: "repo-docs",
  name: "docs",
  path: "/tmp/docs",
  default_branch: "main",
};

function task(
  id: string,
  role: string,
  status: Task["status"],
  assignee?: string,
): Task {
  return {
    id,
    project_id: "p1",
    title: id,
    spec: { description: "", steps: [], files: [], acceptance: [] },
    role,
    status,
    assignee,
    depends_on: [],
    active_ms: 0,
  };
}

function entry(taskId: string, repo: string): MergeEntryDto {
  return {
    id: `e-${taskId}`,
    project: "p1",
    task: taskId,
    repo,
    repo_name: repo,
    branch: "kas/x",
    target: "main",
    step: { type: "queued" },
    attempts: 0,
    queued_at: 1,
    updated_at: 1,
  };
}

test("waiting rows are review tasks not yet queued for that repo", () => {
  const review = task("t-review", "backend", { type: "review" });
  const queued = task("t-queued", "backend", { type: "review" });
  const todo = task("t-todo", "backend", { type: "todo" });
  const waits = waitingReviewTasks(
    BACKEND,
    [BACKEND, FRONTEND],
    [review, queued, todo],
    [],
    [entry("t-queued", BACKEND.id)],
  );
  expect(waits.map((item) => item.id)).toEqual(["t-review"]);
});

test("repos without merge checks have no waiting rows", () => {
  expect(
    waitingReviewTasks(
      BARE,
      [BARE],
      [task("t-review", "backend", { type: "review" })],
      [],
      [],
    ),
  ).toEqual([]);
});

test("task repo mapping prefers checkout, then role, then primary", () => {
  const agents: Agent[] = [
    {
      id: "agent-1",
      project_id: "p1",
      name: "backend",
      role: "backend",
      kind: "worker",
      model: { provider: "claude", model: "sonnet" },
      permission_mode: "manual",
      status: { type: "running" },
      token_usage: {
        input: 0,
        output: 0,
        cache_read: 0,
        cache_write: 0,
      },
      workspace: {
        kind: "worktree",
        cwd: "/tmp/wt",
        repo: FRONTEND.id,
        others: [],
        read_only: [],
      },
    },
  ];
  expect(
    taskRepoIds(
      task("t1", "backend", { type: "review" }, "agent-1"),
      agents,
      [BACKEND, FRONTEND],
    ),
  ).toEqual([FRONTEND.id]);
  expect(
    taskRepoIds(task("t2", "frontend", { type: "review" }), [], [
      BACKEND,
      FRONTEND,
    ]),
  ).toEqual([FRONTEND.id]);
  expect(
    taskRepoIds(task("t3", "docs", { type: "review" }), [], [
      BACKEND,
      FRONTEND,
    ]),
  ).toEqual([BACKEND.id]);
});
