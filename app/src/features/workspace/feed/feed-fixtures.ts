import type {
  AgentEvent,
  AutonomyPolicy,
  AutonomyState,
  FeedEntryDto,
  ReportDto,
  Task,
} from "../../../generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../sample-agents";

export const FEED_PROJECT = SAMPLE_WORKSPACE_PROJECT;
export const FEED_COORD = SAMPLE_AGENTS.find((agent) => agent.kind === "coordinator")!;
export const FEED_BACKEND = SAMPLE_AGENTS.find((agent) => agent.name === "backend")!;
export const FEED_FRONTEND = SAMPLE_AGENTS.find((agent) => agent.name === "frontend")!;

export const TASK_CATALOG = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1";
export const TASK_CART = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa2";
export const REPORT_DONE = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb1";
export const REPORT_BLOCKED = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbb2";
export const FEED_REPORT_DONE = "cccccccc-cccc-4ccc-8ccc-ccccccccccc1";
export const FEED_REPORT_BLOCKED = "cccccccc-cccc-4ccc-8ccc-ccccccccccc2";
export const FEED_STATUS = "cccccccc-cccc-4ccc-8ccc-ccccccccccc3";
export const OTHER_PROJECT = "99999999-9999-4999-8999-999999999999";

const T0 = 1_700_000_100_000;

export const FEED_POLICY: AutonomyPolicy = {
  mode: "semi",
  max_consecutive_failures: 3,
  budget: {},
};

export const FEED_RUNNING: AutonomyState = { kind: "running", since: T0 };

export const FEED_STOPPED: AutonomyState = {
  kind: "stopped",
  reason: { kind: "user_paused" },
  at: T0 + 60_000,
};

export const FEED_TASKS: Task[] = [
  task(TASK_CATALOG, "Catalog search", FEED_BACKEND.id),
  task(TASK_CART, "Cart page", FEED_FRONTEND.id),
];

export const REPORT_DONE_DTO: ReportDto = {
  id: REPORT_DONE,
  project: FEED_PROJECT.id,
  agent: FEED_BACKEND.id,
  task: TASK_CATALOG,
  outcome: "completed",
  summary:
    "Added catalog search with a ranked query path and cursor pagination for the product list.",
  files_changed: [
    "src/catalog/search.rs",
    "src/catalog/api.rs",
    "migrations/0007_catalog_search.sql",
    "src/catalog/rank.rs",
  ],
  learnings: ["Keep ranking in one module."],
  created_at: T0 + 20_000,
};

export const REPORT_BLOCKED_DTO: ReportDto = {
  id: REPORT_BLOCKED,
  project: FEED_PROJECT.id,
  agent: FEED_FRONTEND.id,
  task: TASK_CART,
  outcome: "blocked",
  summary: "Cart page is ready except checkout still needs a currency field.",
  files_changed: ["src/cart/page.tsx", "src/cart/api.ts"],
  learnings: [],
  blockers: "Checkout needs currency from the orders contract.",
  created_at: T0 + 40_000,
};

export const FEED_ENTRIES: FeedEntryDto[] = [
  {
    id: FEED_REPORT_BLOCKED,
    project: FEED_PROJECT.id,
    at: T0 + 40_000,
    kind: { kind: "report", report: REPORT_BLOCKED },
    text: "Cart page blocked",
  },
  {
    id: FEED_STATUS,
    project: FEED_PROJECT.id,
    at: T0 + 30_000,
    kind: { kind: "status" },
    author: FEED_COORD.id,
    text: "Catalog search is done. Next is Cart page.",
  },
  {
    id: FEED_REPORT_DONE,
    project: FEED_PROJECT.id,
    at: T0 + 20_000,
    kind: { kind: "report", report: REPORT_DONE },
    text: "Catalog search done",
  },
];

export const FEED_CHAT: AgentEvent[] = [
  {
    agent_id: FEED_COORD.id,
    seq: 1,
    at: T0 + 10_000,
    kind: { type: "user_message", text: "Please add catalog search." },
  },
  {
    agent_id: FEED_COORD.id,
    seq: 2,
    at: T0 + 15_000,
    kind: {
      type: "assistant_text",
      text: "backend will add catalog search, then frontend takes the cart.",
    },
  },
];

export function olderFeedPage(): FeedEntryDto[] {
  const rows: FeedEntryDto[] = [];
  for (let i = 0; i < 50; i += 1) {
    rows.push({
      id: `dddddddd-dddd-4ddd-8ddd-${String(i).padStart(12, "0")}`,
      project: FEED_PROJECT.id,
      at: T0 - 50_000 + i * 100,
      kind: { kind: "status" },
      text: i === 0 ? "oldest-status-line" : `filler-status-${i}`,
    });
  }
  return rows;
}

function task(id: string, title: string, assignee: Task["assignee"]): Task {
  return {
    id,
    project_id: FEED_PROJECT.id,
    title,
    spec: {
      description: title,
      steps: [],
      files: [],
      acceptance: [],
    },
    role: "backend",
    status: { type: "done" },
    assignee,
    depends_on: [],
    active_ms: 0,
  };
}
