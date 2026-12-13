import type { Agent } from "../../generated";

/**
 * Coordinator first, then workers sorted by name (case-insensitive).
 */
export function sortAgents(agents: readonly Agent[]): Agent[] {
  return [...agents].sort((a, b) => {
    if (a.kind !== b.kind) {
      return a.kind === "coordinator" ? -1 : 1;
    }
    return a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
  });
}
