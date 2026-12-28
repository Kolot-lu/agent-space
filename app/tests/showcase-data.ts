/**
 * The sample project of the README screenshots: an invented shop, its four agents at work.
 */
import { sampleSnapshot } from "../src/features/commands";
import { SAMPLE_PROVIDERS } from "../src/features/settings/sample-models";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import type {
  Agent,
  AgentEvent,
  Command,
  CommandOutput,
  CommandRun,
  FeedEntryDto,
  PhaseView,
  PlanOverview,
  Progress,
  Project,
  QuestionDto,
  ReportDto,
  Task,
  TaskReview,
  TaskStatus,
} from "../src/generated";

const ROOT = "/Users/me/code/shop-api";

/** Ages on screen ("3 min") count from the moment the pictures are made. */
const NOW = Date.now();
const minutesAgo = (minutes: number): number => NOW - minutes * 60_000;

export const PROJECT: Project = {
  ...SAMPLE_WORKSPACE_PROJECT,
  name: "shop-api",
  root: ROOT,
  repos: SAMPLE_WORKSPACE_PROJECT.repos.map((repo) => ({ ...repo, path: ROOT })),
};

const agentNamed = (name: string): Agent => SAMPLE_AGENTS.find((agent) => agent.name === name)!;

const AGENT = {
  coordinator: agentNamed("coordinator"),
  backend: agentNamed("backend"),
  frontend: agentNamed("frontend"),
  tests: agentNamed("tests"),
};

const usage = (input: number, output: number) => ({ input, output, cache_read: input * 3, cache_write: 0 });

export const AGENTS: Agent[] = [
  { ...AGENT.coordinator, status: { type: "running" as const }, token_usage: usage(64_000, 9_000) },
  { ...AGENT.backend, status: { type: "running" as const }, token_usage: usage(182_000, 31_000) },
  { ...AGENT.frontend, status: { type: "running" as const }, token_usage: usage(121_000, 22_000) },
  {
    ...AGENT.tests,
    model: { provider: "claude", model: "haiku" },
    status: { type: "idle" as const },
    token_usage: usage(48_000, 6_000),
  },
].map((agent) => ({ ...agent, project_id: PROJECT.id }));

const id = (kind: number, index: number): string =>
  `${kind}0000000-0000-4000-8000-${String(index).padStart(12, "0")}`;

const PHASE = { catalog: id(2, 1), checkout: id(2, 2), launch: id(2, 3) };

function task(
  index: number,
  title: string,
  phase: string,
  type: TaskStatus["type"],
  agent?: Agent,
): Task {
  return {
    id: id(3, index),
    project_id: PROJECT.id,
    phase_id: phase,
    title,
    spec: { description: "", steps: [], files: [], acceptance: [] },
    role: agent?.role ?? "backend",
    status: { type } as TaskStatus,
    ...(agent != null ? { assignee: agent.id } : {}),
    depends_on: [],
    active_ms: 900_000,
  };
}

export const TASKS: Task[] = [
  task(1, "Product schema", PHASE.catalog, "done", AGENT.backend),
  task(2, "Catalog search", PHASE.catalog, "done", AGENT.backend),
  task(3, "Product pages", PHASE.catalog, "done", AGENT.frontend),
  task(4, "Cart API", PHASE.checkout, "done", AGENT.backend),
  task(5, "Checkout flow", PHASE.checkout, "review", AGENT.frontend),
  task(6, "Payment webhooks", PHASE.checkout, "in_progress", AGENT.backend),
  task(7, "Checkout end-to-end tests", PHASE.checkout, "in_progress", AGENT.tests),
  task(8, "Order confirmation email", PHASE.checkout, "todo"),
  task(9, "Refunds", PHASE.checkout, "todo"),
  task(10, "Admin dashboard", PHASE.launch, "todo"),
  task(11, "Release runbook", PHASE.launch, "todo"),
];

export const REVIEW_TASK = id(3, 5);

const progress = (status: Progress["status"], percent: number): Progress => ({
  status,
  percent,
  tasks_total: 4,
  tasks_done: Math.round(percent / 25),
  hours_total: 16,
  hours_done: (16 * percent) / 100,
});

function phase(
  phaseId: string,
  number: number,
  name: string,
  goal: string,
  exit: string,
  now: Progress,
  hours: number,
): PhaseView {
  return {
    phase: {
      id: phaseId,
      project_id: PROJECT.id,
      number,
      name,
      goal,
      exit_criteria: [exit],
      created_at: minutesAgo(9000),
    },
    progress: now,
    ...(hours > 0
      ? { forecast: { p50_hours: hours, p85_hours: hours * 1.5, samples: 9, confidence: "medium" as const } }
      : {}),
  };
}

const OVERVIEW: PlanOverview = {
  nodes: [],
  edges: [],
  phases: [
    phase(PHASE.catalog, 1, "Catalog", "customers can find products", "search is live", progress("done", 100), 0),
    phase(PHASE.checkout, 2, "Checkout & payments", "customers can pay for an order", "checkout tests green", progress("in_progress", 58), 9),
    phase(PHASE.launch, 3, "Launch", "staff can run the shop", "runbook published", progress("todo", 0), 7),
  ],
  product: progress("in_progress", 64),
  product_forecast: { p50_hours: 16, p85_hours: 23, samples: 9, confidence: "medium" },
};

function report(
  index: number,
  agent: Agent,
  taskId: string,
  minutes: number,
  summary: string,
  files: string[],
): ReportDto {
  return {
    id: id(4, index),
    project: PROJECT.id,
    agent: agent.id,
    task: taskId,
    outcome: "completed",
    summary,
    files_changed: files,
    learnings: [],
    created_at: minutesAgo(minutes),
  };
}

const REPORTS: ReportDto[] = [
  report(2, AGENT.frontend, id(3, 5), 12,
    "The checkout flow is ready for review: address, delivery and payment in three steps.",
    ["web/checkout/page.tsx", "web/checkout/payment.tsx", "web/checkout/api.ts"]),
  report(1, AGENT.backend, id(3, 4), 46,
    "The cart API keeps prices in minor units and merges carts after sign-in.",
    ["src/cart/api.rs", "src/cart/merge.rs", "migrations/0008_cart.sql"]),
];

function line(index: number, minutes: number, text: string, kind: FeedEntryDto["kind"]): FeedEntryDto {
  return { id: id(5, index), project: PROJECT.id, at: minutesAgo(minutes), kind, author: AGENT.coordinator.id, text };
}

const FEED: FeedEntryDto[] = [
  line(3, 12, "Report · Checkout flow", { kind: "report", report: id(4, 2) }),
  line(2, 45, "Cart API is merged. Frontend takes the checkout flow next.", { kind: "status" }),
  line(1, 46, "Report · Cart API", { kind: "report", report: id(4, 1) }),
];

function said(seq: number, minutes: number, type: "user_message" | "assistant_text", text: string): AgentEvent {
  return { agent_id: AGENT.coordinator.id, seq, at: minutesAgo(minutes), kind: { type, text } };
}

const TRANSCRIPT: AgentEvent[] = [
  said(1, 70, "user_message", "Finish checkout this week. Card payments first."),
  said(2, 69, "assistant_text", "Backend takes the cart and the payment webhooks, frontend the checkout flow, and tests covers it end to end."),
];

export const QUESTION: QuestionDto = {
  id: id(6, 1),
  project: PROJECT.id,
  task: id(3, 6),
  asker: AGENT.backend.id,
  text: "A payment can arrive twice. How should the webhook treat the second one?",
  context: "The provider retries a webhook until it gets an answer.",
  blocking: true,
  status: "escalated",
  answer: null,
  inbox_message: null,
  escalate_note: null,
  created_at: minutesAgo(4),
  updated_at: minutesAgo(4),
  answered_at: null,
  escalated_at: minutesAgo(3),
  options: [
    { label: "Ignore it", description: "Keep the event id and answer 200 to a repeat.", recommended: true },
    { label: "Refund it", description: "Treat a repeat as a double charge and send the money back.", recommended: false },
    { label: "Ask a person", description: "Hold the order until someone looks at it.", recommended: false },
  ],
};

function run(
  index: number,
  agent: Agent,
  argv: string[],
  type: CommandRun["class"],
  status: CommandRun["status"],
  progressNow?: CommandRun["progress"],
): CommandRun {
  return {
    id: id(7, index),
    project: PROJECT.id,
    agent: agent.id,
    origin: "run_command",
    argv,
    cwd: ROOT,
    class: type,
    wait: "notify",
    status,
    ...(progressNow != null ? { progress: progressNow } : {}),
    queued_at: NOW - 90_000,
    ...(status.type === "queued" ? {} : { started_at: NOW - 84_000 }),
    ...(status.type === "exited" ? { finished_at: NOW - 30_000 } : {}),
  };
}

const passed: CommandRun["status"] = { type: "exited", code: 0 };

export const RUNS: CommandRun[] = [
  run(1, AGENT.backend, ["cargo", "nextest", "run", "-p", "payments"], "test", { type: "running" },
    { type: "tests", passed: 212, failed: 0, skipped: 0, total: 318 }),
  run(2, AGENT.frontend, ["pnpm", "test:e2e", "checkout"], "e2e", { type: "running" },
    { type: "tests", passed: 18, failed: 0, skipped: 0, total: 24 }),
  run(3, AGENT.tests, ["cargo", "build", "--release"], "build",
    { type: "queued", position: 1, reason: { type: "heavy_slots" } as never }),
  run(4, AGENT.backend, ["cargo", "clippy", "-p", "payments", "--all-targets"], "build", passed),
  run(5, AGENT.backend, ["cargo", "nextest", "run", "-p", "cart"], "test", passed),
  run(6, AGENT.backend, ["sqlx", "migrate", "run"], "other" as CommandRun["class"], passed),
  run(7, AGENT.backend, ["cargo", "fmt", "--check"], "other" as CommandRun["class"], passed),
];

const review = (of: Task): TaskReview => ({
  task: of,
  agent: of.assignee,
  target: {
    type: "worktrees",
    repos: [
      {
        repo: PROJECT.repos[0]?.id ?? id(8, 1),
        repo_name: "shop-api",
        review: {
          branch: "kas/frontend/checkout",
          target: "main",
          commits_ahead: 3,
          files: [
            { path: "web/checkout/page.tsx", added: 164, removed: 12, binary: false },
            { path: "web/checkout/payment.tsx", added: 97, removed: 0, binary: false },
            { path: "web/checkout/api.ts", added: 41, removed: 6, binary: false },
            { path: "web/checkout/checkout.test.tsx", added: 88, removed: 0, binary: false },
          ],
          uncommitted_files: 0,
          conflicts: [],
        },
      },
    ],
  },
});

export function showcaseAnswer(command: Command): CommandOutput {
  switch (command.type) {
    case "list_projects":
      return { type: "projects", projects: [PROJECT] };
    case "list_agents":
      return { type: "agents", agents: AGENTS };
    case "list_tasks":
      return { type: "tasks", tasks: TASKS };
    case "get_reviewer_policy":
      return { type: "reviewer_policy", policy: { enabled: false } };
    case "list_task_reviews":
      return { type: "task_reviews", reviews: [] };
    case "get_task_review":
      return { type: "task_review", review: review(TASKS.find((t) => t.id === command.task)!) };
    case "get_plan_overview":
      return { type: "plan_overview", overview: OVERVIEW };
    case "get_plan_layout":
      return { type: "plan_layout", layout: { boxes: [] } };
    case "list_feed":
      return { type: "feed", entries: FEED };
    case "list_reports":
      return { type: "reports", reports: REPORTS };
    case "tail_events":
      return {
        type: "agent_events",
        events: command.agent === AGENT.coordinator.id ? TRANSCRIPT.filter((e) => e.seq > command.after_seq) : [],
      };
    case "list_questions":
      return { type: "questions", questions: [QUESTION] };
    case "list_messages":
      return { type: "messages", messages: [] };
    case "list_pending_permissions":
      return { type: "permissions", requests: [] };
    case "list_providers":
      return { type: "providers", providers: [...SAMPLE_PROVIDERS] };
    case "get_system_load":
      return { type: "system_load", snapshot: sampleSnapshot({ ram: 58, cpu: 37, heavy: 2, queued: 1 }) };
    case "list_commands":
      return { type: "commands", commands: RUNS };
    case "get_autonomy":
      return {
        type: "autonomy",
        policy: { mode: "semi", max_consecutive_failures: 3, budget: {} },
        state: { kind: "running", since: 1 },
        tokens_used: 0,
        minutes_used: 0,
      };
    default:
      return { type: "done" };
  }
}
