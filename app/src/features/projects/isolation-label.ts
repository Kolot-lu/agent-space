import type { IsolationMode } from "../../generated";

/** Short label for the Projects table isolation column. */
export function isolationLabel(mode: IsolationMode): string {
  return mode === "in_place" ? "In place" : "Worktrees";
}
