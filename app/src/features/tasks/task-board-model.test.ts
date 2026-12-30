import { expect, test } from "nsh/test";
import type { Agent, Task } from "../../generated";
import { DONE_LIMIT, assigneeView, newestFirst, summaryLine } from "./task-board-model";

const PROJECT = "11111111-1111-4111-8111-111111111111";

function task(id: string, assignee?: string): Task {
  return {
    id,
    project_id: PROJECT,
    title: id,
    spec: { description: "", steps: [], files: [], acceptance: [] },
    role: "backend",
    status: { type: "done" },
    assignee,
    depends_on: [],
    active_ms: 0,
  };
}

function agent(id: string, status: Agent["status"], removed = false): Agent {
  return {
    id,
    project_id: PROJECT,
    name: `agent-${id}`,
    role: "backend",
    kind: "worker",
    model: { provider: "claude", model: "sonnet" },
    permission_mode: "manual",
    status,
    token_usage: { input_tokens: 0, output_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0, cost_usd: null },
    ...(removed ? { removed_at: 1 } : {}),
  } as unknown as Agent;
}

test("a card shows the first line of the report, without marks, cut with an ellipsis", () => {
  expect(summaryLine("Added export.\n\n## What changed\n- more")).toBe("Added export.");
  expect(summaryLine("\n\n## Heading line\ntext")).toBe("Heading line");
  expect(summaryLine("- first item")).toBe("first item");
  expect(summaryLine(undefined)).toBe("");
  expect(summaryLine("   \n  ")).toBe("");
  const long = summaryLine("x".repeat(500));
  expect(long.length).toBe(120);
  expect(long.endsWith("…")).toBe(true);
});

test("the assignee is unassigned, working, idle, asleep or removed", () => {
  const agents = [
    agent("a", { type: "running" }),
    agent("b", { type: "idle" }),
    agent("c", { type: "asleep" }),
    agent("d", { type: "idle" }, true),
  ];
  expect(assigneeView(task("t"), agents)).toEqual({ kind: "unassigned" });
  expect(assigneeView(task("t", "a"), agents)).toMatchObject({ kind: "working", name: "agent-a", provider: "claude" });
  expect(assigneeView(task("t", "b"), agents).kind).toBe("idle");
  expect(assigneeView(task("t", "c"), agents).kind).toBe("asleep");
  expect(assigneeView(task("t", "d"), agents).kind).toBe("removed");
  expect(assigneeView(task("t", "gone"), agents)).toMatchObject({ kind: "removed", name: "Removed agent" });
});

test("Done is newest first and the limit is twenty", () => {
  expect(DONE_LIMIT).toBe(20);
  expect(newestFirst([task("0001"), task("0003"), task("0002")]).map((t) => t.id)).toEqual(["0003", "0002", "0001"]);
});
