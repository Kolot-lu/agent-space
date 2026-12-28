import type { Agent, Sender } from "../../generated";

/** Who did something to a task, in the user's words. */
export function personName(by: Sender, agents: readonly Agent[]): string {
  if (by.type === "user") {
    return "You";
  }
  if (by.type === "system") {
    return "KAS";
  }
  return agents.find((agent) => agent.id === by.id)?.name ?? "An agent";
}

/** `YYYY-MM-DD HH:MM` in the local zone. */
export function formatDateTime(atMs: number): string {
  const date = new Date(atMs);
  const two = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())} ${two(date.getHours())}:${two(date.getMinutes())}`;
}
