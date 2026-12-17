import { expect, test } from "nsh/test";
import type { CommandRun } from "../../generated";
import { listKillableRuns, newestHeavyId } from "./killable";

function run(input: {
  readonly id: string;
  readonly origin?: CommandRun["origin"];
  readonly class?: CommandRun["class"];
  readonly peakRss?: number;
  readonly startedAt?: number;
}): CommandRun {
  return {
    id: input.id,
    project: "p1",
    agent: "a1",
    origin: input.origin ?? "run_command",
    argv: ["cmd"],
    cwd: "/tmp",
    class: input.class ?? "test",
    wait: "notify",
    status: { type: "running", pid: 1 },
    queued_at: 1,
    started_at: input.startedAt ?? 10,
    peak_rss_bytes: input.peakRss,
  };
}

test("lists non-observed running sorted by RSS then newest; preselects newest heavy", () => {
  const runs = [
    run({ id: "old-heavy", peakRss: 100, startedAt: 10, class: "test" }),
    run({ id: "new-heavy", peakRss: 50, startedAt: 30, class: "e2e" }),
    run({ id: "mid", peakRss: 200, startedAt: 20, class: "build" }),
    run({ id: "observed", origin: "observed", peakRss: 999, class: "server" }),
    run({
      id: "light",
      peakRss: 80,
      startedAt: 40,
      class: "other",
      origin: "acp_terminal",
    }),
  ];
  const listed = listKillableRuns(runs);
  expect(listed.map((item) => item.id)).toEqual([
    "mid",
    "old-heavy",
    "light",
    "new-heavy",
  ]);
  expect(newestHeavyId(runs)).toBe("new-heavy");
});
