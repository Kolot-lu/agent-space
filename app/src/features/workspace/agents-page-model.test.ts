import { expect, test } from "nsh/test";
import type { Agent, AgentId, CommandRun } from "../../generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "./sample-agents";
import {
  agentRuns,
  agentsSummary,
  agentsSummaryDetail,
  commandsPanelAgent,
  projectCommandCounts,
} from "./agents-page-model";

const byName = (name: string): Agent => SAMPLE_AGENTS.find((a) => a.name === name)!;

function run(id: string, agent: AgentId, status: CommandRun["status"], at: number): CommandRun {
  return {
    id,
    project: SAMPLE_WORKSPACE_PROJECT.id,
    agent,
    origin: "run_command",
    wait: "notify",
    cwd: "/w",
    argv: ["cargo", "test"],
    class: "test",
    status,
    queued_at: at,
    finished_at: status.type === "exited" ? at + 1 : undefined,
  } as CommandRun;
}

test("summary counts running, waiting and paused agents", () => {
  const summary = agentsSummary(SAMPLE_AGENTS);
  expect(summary.total).toBe(SAMPLE_AGENTS.length);
  expect(summary.running + summary.waiting + summary.paused).toBeLessThanOrEqual(summary.total);
  expect(agentsSummaryDetail({ ...summary, running: 2, waiting: 0, paused: 1 })).toBe(
    "2 running · 1 paused",
  );
  expect(agentsSummaryDetail({ ...summary, running: 0, waiting: 0, paused: 0 })).toBe(
    "none working",
  );
});

test("an agent's commands: running, queued by position, then newest finished", () => {
  const id = byName("backend").id;
  const other = byName("frontend").id;
  const runs = [
    run("done-old", id, { type: "exited", code: 0 }, 1),
    run("q2", id, { type: "queued", position: 2, reason: { type: "heavy_cap" } } as never, 5),
    run("run", id, { type: "running" }, 4),
    run("q1", id, { type: "queued", position: 1, reason: { type: "heavy_cap" } } as never, 6),
    run("done-new", id, { type: "exited", code: 1 }, 3),
    run("theirs", other, { type: "running" }, 2),
  ];
  expect(agentRuns(runs, id).map((r) => r.id)).toEqual(["run", "q1", "q2", "done-new", "done-old"]);
  expect(projectCommandCounts(runs, SAMPLE_WORKSPACE_PROJECT.id)).toEqual({ running: 2, queued: 2 });
});

test("the commands panel shows the chosen agent, else the coordinator first", () => {
  expect(commandsPanelAgent(SAMPLE_AGENTS, null)?.name).toBe("coordinator");
  expect(commandsPanelAgent(SAMPLE_AGENTS, byName("tests").id)?.name).toBe("tests");
  expect(commandsPanelAgent([], null)).toBe(null);
});
