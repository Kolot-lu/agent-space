import type {
  Agent,
  CommandClass,
  CommandLimits,
  CommandRun,
  CommandStatus,
  Project,
  QueueReason,
  SystemLoadSnapshot,
} from "../../../generated";
import { SAMPLE_WORKSPACE_PROJECT } from "../../workspace/sample-agents";

/** Anchored at module load so screenshot elapsed times stay human-scale. */
export const NOW = Date.now();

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

export const LIMITS: CommandLimits = {
  heavy_cap: 2,
  min_ram_available_percent: 15,
  max_cpu_percent: 90,
  act_ram_percent: 95,
  memory_policy: "ask",
};

export const HEAVY_FULL: QueueReason = { type: "heavy_cap", running: 2, cap: 2 };
export const RAM_WAIT: QueueReason = { type: "memory", used_percent: 88 };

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

export function queuedRun(input: {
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

export const QUEUED_PAIR = [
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
