import type { Agent, QuestionDto, Task } from "../../generated";

/** "just now", "5 min", "3 h" or "2 d". */
export function waitedFor(since: number, now: number): string {
  const minutes = Math.floor(Math.max(0, now - since) / 60_000);
  if (minutes < 1) {
    return "just now";
  }
  if (minutes < 60) {
    return `${minutes} min`;
  }
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} h` : `${Math.floor(hours / 24)} d`;
}

/** "frontend asks", "frontend, backend ask". */
export function askersLine(question: QuestionDto, agents: readonly Agent[]): string {
  const waiting = question.waiting ?? [];
  const ids = waiting.length > 0 ? waiting : [question.asker];
  const names = ids.map((id) => agents.find((agent) => agent.id === id)?.name ?? "Agent");
  return `${names.join(", ")} ${names.length > 1 ? "ask" : "asks"}`;
}

export function taskTitleOf(question: QuestionDto, tasks?: readonly Task[] | null): string {
  return tasks?.find((task) => task.id === question.task)?.title ?? "";
}
