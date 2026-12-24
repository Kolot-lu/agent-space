import type { ToolCheck } from "../../generated";

export type GitRowState = "checking" | "found" | "missing" | "unknown";

/**
 * What the git row shows. No answer yet is "checking", never "missing": the
 * first Doctor report decides. If the check ended without any answer the state
 * is "unknown" instead of a wrong "Not found".
 */
export function gitRowState(
  tool: ToolCheck | null,
  checking: boolean,
): GitRowState {
  if (tool == null) {
    return checking ? "checking" : "unknown";
  }
  return tool.installed === true ? "found" : "missing";
}
