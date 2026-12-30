import type { Agent, AgentId, Task } from "../../generated";

/** Finished tasks a Done column shows before "Show all". */
export const DONE_LIMIT = 20;

/** Longest summary line a card shows. */
export const SUMMARY_MAX = 120;

/**
 * One short line of a hand-in report for a card: its first line with the list and heading
 * marks dropped, cut with "…". Empty when there is nothing to show.
 */
export function summaryLine(summary: string | undefined, max: number = SUMMARY_MAX): string {
  if (summary == null) {
    return "";
  }
  const first =
    summary
      .split("\n")
      .map((line) => line.replace(/^[\s#>*\-•]+/, "").trim())
      .find((line) => line !== "") ?? "";
  return first.length > max ? `${first.slice(0, max - 1).trimEnd()}…` : first;
}

export type AssigneeState = "working" | "idle" | "asleep" | "removed";

/** Who a card names: nobody, or an agent with how it is doing. */
export type AssigneeView =
  | { readonly kind: "unassigned" }
  | {
      readonly kind: AssigneeState;
      readonly id: AgentId;
      readonly name: string;
      readonly provider: string;
    };

const WORKING: ReadonlySet<string> = new Set([
  "starting",
  "running",
  "waiting_permission",
  "waiting_limit",
]);

/** The assignee of `task` in the words of the card. */
export function assigneeView(task: Task, agents: readonly Agent[]): AssigneeView {
  if (task.assignee == null) {
    return { kind: "unassigned" };
  }
  const agent = agents.find((candidate) => candidate.id === task.assignee);
  if (agent == null) {
    return { kind: "removed", id: task.assignee, name: "Removed agent", provider: "" };
  }
  const kind: AssigneeState =
    agent.removed_at != null
      ? "removed"
      : WORKING.has(agent.status.type)
        ? "working"
        : agent.status.type === "asleep"
          ? "asleep"
          : "idle";
  return { kind, id: agent.id, name: agent.name, provider: agent.model.provider };
}

/** Word for the state dot (never colour alone). */
export const ASSIGNEE_STATE_LABEL: Readonly<Record<AssigneeState, string>> = {
  working: "working",
  idle: "idle",
  asleep: "asleep",
  removed: "removed",
};

/** Newest first: task ids are time ordered, so the larger id was made later. */
export function newestFirst(tasks: readonly Task[]): Task[] {
  return [...tasks].sort((a, b) => (a.id < b.id ? 1 : a.id > b.id ? -1 : 0));
}
