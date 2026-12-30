import { expect, test } from "nsh/test";
import type { Agent, CommandRun, Task } from "../../generated";
import { REMOVED_AGENT, commandLabel, describeRun, tildeHome } from "./who";

function run(extra: Partial<CommandRun>): CommandRun {
  return { id: "r1", project: "p1", agent: "a1", argv: ["cargo", "test"], ...extra } as CommandRun;
}
const worker = {
  id: "a1",
  name: "core-2",
  model: { provider: "claude" },
  removed_at: null,
} as unknown as Agent;
const task = { id: "t1", title: "Providers page" } as unknown as Task;

test("a description is the headline, the agent and task are resolved", () => {
  const who = describeRun(run({ description: "Full check", task: "t1" }), [worker], [task]);
  expect(who.headline).toBe("Full check");
  expect(who.described).toBe(true);
  expect(who.agentName).toBe("core-2");
  expect(who.agentId).toBe("a1");
  expect(who.provider).toBe("claude");
  expect(who.taskTitle).toBe("Providers page");
});

test("without a description the headline comes from the command", () => {
  const who = describeRun(run({ argv: ["nice", "-n", "15", "cargo", "test", "-p", "x"] }), [worker], []);
  expect(who.headline).toBe("cargo test");
  expect(who.described).toBe(false);
  expect(who.taskId).toBeNull();
});

test("a removed agent keeps the stored name, or reads removed agent", () => {
  const stored = describeRun(run({ agent_name: "old-bot" }), [], []);
  expect(stored.agentName).toBe("old-bot");
  expect(stored.agentId).toBeNull();
  expect(describeRun(run({}), [], []).agentName).toBe(REMOVED_AGENT);
  const gone = { ...worker, removed_at: "2026-01-01" } as unknown as Agent;
  expect(describeRun(run({}), [gone], []).agentId).toBeNull();
});

test("labels and the home folder", () => {
  expect(commandLabel(["sh", "-c", "echo hi"])).toBe("sh script");
  expect(tildeHome("cd /Users/anna/proj && ls")).toBe("cd ~/proj && ls");
});
