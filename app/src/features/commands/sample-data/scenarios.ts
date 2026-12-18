import type { CommandRun } from "../../../generated";
import {
  HEAVY_FULL,
  QUEUED_PAIR,
  RAM_WAIT,
  queuedRun,
  sampleRun,
} from "./builders";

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
