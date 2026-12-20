import type { Task, TaskContextView } from "../src/generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";

export const CONTEXT_PROJECT = SAMPLE_WORKSPACE_PROJECT.id;
export const CONTEXT_BACKEND = SAMPLE_AGENTS.find((a) => a.name === "backend")!;

export const CONTEXT_TASK_SNAPSHOT =
  "11111111-1111-4111-8111-111111111301" as const;
export const CONTEXT_TASK_OTHER =
  "11111111-1111-4111-8111-111111111302" as const;
export const CONTEXT_TASK_EMPTY =
  "11111111-1111-4111-8111-111111111303" as const;

const SPEC = {
  description: "Show the pack the agent received.",
  steps: ["Open the task", "Read the context tab"],
  files: ["app/src/features/tasks/task-detail.tsx"],
  acceptance: ["Sections appear in pack order"],
};

function task(
  id: string,
  title: string,
  assignee?: Task["assignee"],
): Task {
  return {
    id,
    project_id: CONTEXT_PROJECT,
    title,
    spec: SPEC,
    role: "backend",
    status: { type: "in_progress" },
    assignee,
    depends_on: [],
    active_ms: 600_000,
  };
}

export const CONTEXT_TASKS: Task[] = [
  task(CONTEXT_TASK_SNAPSHOT, "Catalog search ranking", CONTEXT_BACKEND.id),
  task(CONTEXT_TASK_OTHER, "Catalog search cache", CONTEXT_BACKEND.id),
  task(CONTEXT_TASK_EMPTY, "Unassigned draft"),
];

const TWO_HOURS_MS = 2 * 3_600_000;

/**
 * Snapshot with every source kind, a dropped count, a long item and notes.
 */
export function snapshotFor(taskId: string, tokens: number): TaskContextView {
  return {
    kind: "at_start",
    agent_id: CONTEXT_BACKEND.id,
    delivered_at: Date.now() - TWO_HOURS_MS,
    budget: 12_000,
    tokens,
    notes: ["Keyword-only search; embeddings were unavailable."],
    sections: [
      {
        kind: "task",
        tokens: 420,
        dropped: 0,
        items: [
          {
            text: "Catalog search ranking\nKeep the existing ranker.",
            tokens: 420,
            source: { type: "task", id: taskId },
          },
        ],
      },
      {
        kind: "overview",
        tokens: 800,
        dropped: 0,
        items: [
          {
            text: "shop-api serves catalog search.",
            tokens: 800,
            source: { type: "summary", path: "" },
          },
        ],
      },
      {
        kind: "modules",
        tokens: 1_100,
        dropped: 3,
        items: [
          {
            text: "catalog owns search.",
            tokens: 700,
            source: { type: "summary", path: "crates/catalog" },
          },
          {
            text: "catalog::search ranks hits.",
            tokens: 400,
            source: { type: "summary", path: "crates/catalog/src" },
          },
        ],
      },
      {
        kind: "code_map",
        tokens: 640,
        dropped: 0,
        items: [
          {
            text: "fn find ranks hits.",
            tokens: 640,
            source: {
              type: "symbol",
              path: "crates/catalog/src/search.rs",
              qualified: "search::find",
            },
          },
        ],
      },
      {
        kind: "records",
        tokens: 510,
        dropped: 0,
        items: [
          {
            text: "Prefer trigram index for prefix search.",
            tokens: 510,
            source: {
              type: "record",
              id: "22222222-2222-4222-8222-222222222201",
            },
          },
        ],
      },
      {
        kind: "rules",
        tokens: 380,
        dropped: 0,
        items: [
          {
            text: "No unwrap outside tests.",
            tokens: 380,
            source: {
              type: "record",
              id: "22222222-2222-4222-8222-222222222202",
            },
          },
        ],
      },
      {
        kind: "messages",
        tokens: 210,
        dropped: 0,
        items: [
          {
            text: "Coordinator: keep the public search API.",
            tokens: 210,
            source: {
              type: "message",
              id: "33333333-3333-4333-8333-333333333301",
            },
          },
        ],
      },
    ],
  };
}

export function liveFor(taskId: string): TaskContextView {
  return {
    ...snapshotFor(taskId, 1_200),
    kind: "live",
    agent_id: null,
    delivered_at: null,
    notes: ["Built just now from the current memory index."],
  };
}

export const SNAPSHOT_MAIN = snapshotFor(CONTEXT_TASK_SNAPSHOT, 9_400);
export const SNAPSHOT_OTHER = snapshotFor(CONTEXT_TASK_OTHER, 2_100);
