import { expect, test } from "nsh/test";
import {
  agentCommandHint,
  agentCommandHintFor,
  selectAgentActiveRun,
} from "./agent-waiting";
import { sampleRun } from "./sample-data";

const AGENT = "agent-backend";
const OTHER = "agent-frontend";

test("selectAgentActiveRun prefers running over queued", () => {
  const running = sampleRun({
    id: "r1",
    agent: AGENT,
    argv: ["cargo", "test", "-p", "orders"],
    class: "test",
    status: { type: "running", pid: 1 },
    progress: { type: "tests", passed: 12, failed: 0, skipped: 0, total: 40 },
    queuedAgo: 60_000,
    startedAgo: 30_000,
  });
  const queued = sampleRun({
    id: "q1",
    agent: AGENT,
    argv: ["cargo", "build"],
    class: "build",
    status: {
      type: "queued",
      position: 1,
      reason: { type: "memory", used_percent: 88 },
    },
    queuedAgo: 10_000,
  });
  const other = sampleRun({
    id: "r2",
    agent: OTHER,
    argv: ["pnpm", "test"],
    class: "test",
    status: { type: "running", pid: 2 },
    queuedAgo: 20_000,
    startedAgo: 10_000,
  });
  expect(selectAgentActiveRun([queued, running, other], AGENT)?.id).toBe("r1");
});

test("selectAgentActiveRun picks lowest queued position", () => {
  const second = sampleRun({
    id: "q2",
    agent: AGENT,
    argv: ["cargo", "test"],
    class: "test",
    status: {
      type: "queued",
      position: 2,
      reason: { type: "memory", used_percent: 88 },
    },
    queuedAgo: 20_000,
  });
  const first = sampleRun({
    id: "q1",
    agent: AGENT,
    argv: ["cargo", "build"],
    class: "build",
    status: {
      type: "queued",
      position: 1,
      reason: { type: "heavy_cap", running: 2, cap: 2 },
    },
    queuedAgo: 40_000,
  });
  expect(selectAgentActiveRun([second, first], AGENT)?.id).toBe("q1");
});

test("selectAgentActiveRun ignores finished and other agents", () => {
  const finished = sampleRun({
    id: "f1",
    agent: AGENT,
    argv: ["cargo", "test"],
    class: "test",
    status: { type: "exited", code: 0 },
    queuedAgo: 100_000,
    startedAgo: 90_000,
    finishedAgo: 80_000,
  });
  expect(selectAgentActiveRun([finished], AGENT)).toBe(null);
  expect(agentCommandHintFor([], AGENT)).toBe(null);
});

test("agentCommandHint formats running with progress or elapsed", () => {
  const withProgress = sampleRun({
    id: "r1",
    agent: AGENT,
    argv: ["cargo", "test", "-p", "orders"],
    class: "test",
    status: { type: "running", pid: 1 },
    progress: { type: "tests", passed: 12, failed: 0, skipped: 0, total: 40 },
    queuedAgo: 60_000,
    startedAgo: 30_000,
  });
  expect(agentCommandHint(withProgress)?.text).toBe(
    "running: cargo test · 12/40",
  );
  const noProgress = sampleRun({
    id: "r2",
    agent: AGENT,
    argv: ["pnpm", "lint"],
    class: "other",
    status: { type: "running", pid: 2 },
    queuedAgo: 60_000,
    startedAgo: 45_000,
  });
  const now = (noProgress.started_at ?? 0) + 65_000;
  expect(agentCommandHint(noProgress, { now })?.text).toBe(
    "running: pnpm lint · 1m 05s",
  );
});

test("agentCommandHint formats queued with position and reason", () => {
  const queued = sampleRun({
    id: "q1",
    agent: AGENT,
    argv: ["cargo", "test", "-p", "orders"],
    class: "test",
    status: {
      type: "queued",
      position: 2,
      reason: { type: "memory", used_percent: 88 },
    },
    queuedAgo: 20_000,
  });
  expect(agentCommandHint(queued)?.text).toBe(
    "waiting: cargo test · queued #2 · RAM 88 %",
  );
  expect(agentCommandHint(queued, { includeReason: false })?.text).toBe(
    "waiting: cargo test · queued #2",
  );
});
