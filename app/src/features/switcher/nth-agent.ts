import type { Agent } from "../../generated";
import { sortAgents } from "../workspace/sort-agents";

/**
 * Resolves agent N (1..9) in sidebar order. Returns null when out of range.
 */
export function resolveNthAgent(
  agents: readonly Agent[],
  n: number,
): Agent | null {
  if (!Number.isInteger(n) || n < 1 || n > 9) {
    return null;
  }
  const ordered = sortAgents(agents);
  return ordered[n - 1] ?? null;
}
