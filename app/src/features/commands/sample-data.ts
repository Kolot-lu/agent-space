import type {
  Agent,
  CommandClass,
  CommandLimits,
  CommandRun,
  CommandStatus,
  Project,
  QueueReason,
  SystemLoadSnapshot,
} from "../../generated";
import { SAMPLE_WORKSPACE_PROJECT } from "../workspace/sample-agents";

/** Anchored at module load so screenshot elapsed times stay human-scale. */
const NOW = Date.now();

const EMPTY_USAGE = {
  input: 0,
  output: 0,
  cache_read: 0,
  cache_write: 0,
} as const;

export const SAMPLE_COMMAND_PROJECT: Project = {
  ...SAMPLE_WORKSPACE_PROJECT,
  id: "proj-shop",
  name: "shop-api",
};

export const SAMPLE_COMMAND_DOCS: Project = {
  ...SAMPLE_WORKSPACE_PROJECT,
  id: "proj-docs",
  name: "api-docs",
  root: "/tmp/api-docs",
};

function sampleAgent(id: string, name: string): Agent {
  return {
    id,
    project_id: "proj-shop",
    name,
    role: name,
    kind: "worker",
    model: { provider: "claude", model: "sonnet" },
    permission_mode: "manual",
    status: { type: "idle" },
    token_usage: { ...EMPTY_USAGE },
  };
}

export const SAMPLE_COMMAND_AGENTS: Agent[] = [
  sampleAgent("agent-frontend", "frontend"),
  sampleAgent("agent-backend", "backend"),
  sampleAgent("agent-tests", "tests"),
];

const LIMITS: CommandLimits = {
  heavy_cap: 2,
  min_ram_available_percent: 15,
  max_cpu_percent: 90,
  act_ram_percent: 95,
  memory_policy: "ask",
};

const HEAVY_FULL: QueueReason = { type: "heavy_cap", running: 2, cap: 2 };
const RAM_WAIT: QueueReason = { type: "memory", used_percent: 88 };

type SampleRunInput = {
  readonly id: string;
  readonly agent?: string;
  readonly project?: string;
  readonly argv: string[];
  readonly class: CommandClass;
  readonly status: CommandStatus;
  readonly queuedAgo: number;
  readonly startedAgo?: number;
  readonly finishedAgo?: number;
  readonly progress?: CommandRun["progress"];
  readonly peakRss?: number;
  readonly pid?: number;
};

/**
 * Builds one sample {@link CommandRun} from overrides.
 */
export function sampleRun(input: SampleRunInput): CommandRun {
  return {
    id: input.id,
    project: input.project ?? "proj-shop",
    agent: input.agent,
    origin: "run_command",
    wait: "notify",
    cwd: "/tmp/shop-api",
    argv: input.argv,
    class: input.class,
    status: input.status,
    progress: input.progress,
    queued_at: NOW - input.queuedAgo,
    started_at:
      input.startedAgo != null ? NOW - input.startedAgo : undefined,
    finished_at:
      input.finishedAgo != null ? NOW - input.finishedAgo : undefined,
    peak_rss_bytes: input.peakRss,
  };
}

function queuedRun(input: {
  readonly id: string;
  readonly agent: string;
  readonly argv: string[];
  readonly class: CommandClass;
  readonly position: number;
  readonly reason: QueueReason;
  readonly queuedAgo: number;
  readonly project?: string;
}): CommandRun {
  return sampleRun({
    id: input.id,
    agent: input.agent,
    project: input.project,
    argv: input.argv,
    class: input.class,
    status: {
      type: "queued",
      position: input.position,
      reason: input.reason,
    },
    queuedAgo: input.queuedAgo,
  });
}

const QUEUED_PAIR = [
  {
    id: "cmd-q1",
    agent: "agent-tests",
    argv: ["cargo", "test", "-p", "payments"],
    class: "test" as const,
    position: 1,
    reason: HEAVY_FULL,
    queuedAgo: 60_000,
  },
  {
    id: "cmd-q2",
    agent: "agent-backend",
    argv: ["cargo", "test", "-p", "orders"],
    class: "test" as const,
    position: 2,
    reason: HEAVY_FULL,
    queuedAgo: 45_000,
  },
];

/** Normal view: queued + running + finished. */
export const SAMPLE_COMMANDS_NORMAL: CommandRun[] = [
  ...QUEUED_PAIR.map(queuedRun),
  sampleRun({
    id: "cmd-r1",
    agent: "agent-frontend",
    argv: ["pnpm", "test:e2e", "--project=chromium"],
    class: "e2e",
    status: { type: "running", pid: 4122 },
    progress: { type: "tests", passed: 126, failed: 2, skipped: 0, total: 240 },
    queuedAgo: 200_000,
    startedAgo: 190_000,
    peakRss: 3_300_000_000,
  }),
  sampleRun({
    id: "cmd-r2",
    agent: "agent-backend",
    argv: ["cargo", "build", "-p", "orders", "--release"],
    class: "build",
    status: { type: "running", pid: 4201 },
    progress: { type: "build", done: 212, total: 318 },
    queuedAgo: 80_000,
    startedAgo: 62_000,
    peakRss: 2_400_000_000,
  }),
  sampleRun({
    id: "cmd-f1",
    agent: "agent-frontend",
    argv: ["pnpm", "lint"],
    class: "other",
    status: { type: "exited", code: 0 },
    queuedAgo: 400_000,
    startedAgo: 380_000,
    finishedAgo: 358_000,
  }),
  sampleRun({
    id: "cmd-f2",
    agent: "agent-tests",
    argv: ["cargo", "test", "-p", "catalog"],
    class: "test",
    status: { type: "exited", code: 0 },
    progress: { type: "tests", passed: 240, failed: 0, skipped: 0, total: 240 },
    queuedAgo: 600_000,
    startedAgo: 580_000,
    finishedAgo: 455_000,
  }),
  sampleRun({
    id: "cmd-f3",
    agent: "agent-frontend",
    argv: ["pnpm", "test:e2e", "--project=firefox"],
    class: "e2e",
    status: {
      type: "killed",
      by: { type: "user" },
      reason: "stuck on checkout spec",
    },
    queuedAgo: 900_000,
    startedAgo: 880_000,
    finishedAgo: 628_000,
  }),
  sampleRun({
    id: "cmd-f4",
    project: "proj-docs",
    agent: "agent-backend",
    argv: ["cargo", "build"],
    class: "build",
    status: { type: "exited", code: 101 },
    queuedAgo: 1_100_000,
    startedAgo: 1_080_000,
    finishedAgo: 1_029_000,
  }),
];

/** Empty queue on a quiet machine. */
export const SAMPLE_COMMANDS_EMPTY: CommandRun[] = [];

/** Cap reached with several queued. */
export const SAMPLE_COMMANDS_BUSY: CommandRun[] = [
  ...SAMPLE_COMMANDS_NORMAL.filter((run) => run.status.type !== "queued"),
  ...QUEUED_PAIR.map(queuedRun),
  queuedRun({
    id: "cmd-q3",
    project: "proj-docs",
    agent: "agent-backend",
    argv: ["npm", "run", "build"],
    class: "build",
    position: 3,
    reason: RAM_WAIT,
    queuedAgo: 40_000,
  }),
  queuedRun({
    id: "cmd-q4",
    agent: "agent-frontend",
    argv: ["pnpm", "test:e2e", "--project=webkit"],
    class: "e2e",
    position: 4,
    reason: RAM_WAIT,
    queuedAgo: 35_000,
  }),
  queuedRun({
    id: "cmd-q5",
    agent: "agent-backend",
    argv: ["cargo", "build", "--release"],
    class: "build",
    position: 5,
    reason: RAM_WAIT,
    queuedAgo: 30_000,
  }),
  queuedRun({
    id: "cmd-q6",
    agent: "agent-tests",
    argv: ["cargo", "test", "-p", "catalog"],
    class: "test",
    position: 6,
    reason: HEAVY_FULL,
    queuedAgo: 25_000,
  }),
];

/** Waiting on RAM. */
export const SAMPLE_COMMANDS_MEMORY: CommandRun[] = SAMPLE_COMMANDS_NORMAL.map(
  (run) => {
    if (run.status.type !== "queued") {
      return run.status.type === "running" && run.id === "cmd-r2"
        ? { ...run, peak_rss_bytes: 5_800_000_000 }
        : run;
    }
    return {
      ...run,
      status: {
        type: "queued" as const,
        position: run.status.position,
        reason: RAM_WAIT,
      },
    };
  },
);

/** Finished with a user kill note at the top. */
export const SAMPLE_COMMANDS_KILLED: CommandRun[] = [
  sampleRun({
    id: "cmd-fk",
    agent: "agent-backend",
    argv: ["cargo", "test", "-p", "orders"],
    class: "test",
    status: {
      type: "killed",
      by: { type: "user" },
      reason: "too slow, freeing a slot",
    },
    progress: { type: "tests", passed: 12, failed: 0, skipped: 0, total: 40 },
    queuedAgo: 300_000,
    startedAgo: 280_000,
    finishedAgo: 172_000,
  }),
  ...SAMPLE_COMMANDS_NORMAL.filter((run) => run.status.type !== "queued"),
  ...SAMPLE_COMMANDS_NORMAL.filter((run) => run.status.type === "queued"),
];

export function sampleSnapshot(view: {
  readonly ram: number;
  readonly cpu: number;
  readonly heavy?: number;
  readonly queued?: number;
  readonly runningHeavy?: number;
}): SystemLoadSnapshot {
  const total = 64 * 1024 * 1024 * 1024;
  return {
    load: {
      ram_used_percent: view.ram,
      ram_total_bytes: total,
      ram_available_bytes: Math.round(total * (1 - view.ram / 100)),
      swap_used_percent: 10,
      cpu_percent: view.cpu,
      sampled_at: NOW,
    },
    running_heavy: view.runningHeavy ?? Math.min(view.heavy ?? 2, 2),
    limits: { ...LIMITS, heavy_cap: view.heavy ?? 2 },
    queued: view.queued ?? 0,
  };
}

export const SAMPLE_OUTPUT_KILLED = [
  "running 40 tests",
  "test orders::create ... ok",
  "test orders::cancel ... ok",
  "…",
  "test orders::refund_partial ... ok   (12/40)",
  "",
  "Killed by you: too slow, freeing a slot",
  "exit 143",
];
