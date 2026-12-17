import type { Project, ProjectId } from "../../generated";
import type { PanicPreview, PanicReport } from "../../api/panic";
import type { PanicPreviewView, PanicResultView } from "./preview";

/**
 * Maps a wire preview onto dialog props; project names from the session list.
 */
export function panicPreviewView(
  preview: PanicPreview,
  projects: readonly Project[],
): PanicPreviewView {
  return {
    runningCommands: preview.running_commands,
    queuedCommands: preview.queued_commands,
    agentCount: preview.agents.length,
    projectNames: projectNames(preview.projects, projects),
  };
}

/** Maps a wire report onto the result banner. */
export function panicResultView(report: PanicReport): PanicResultView {
  return {
    killedCommands: report.killed_commands,
    cancelledCommands: report.cancelled_commands,
    pausedAgents: report.paused_agents.length,
    failures: [...report.failures],
  };
}

function projectNames(
  ids: readonly ProjectId[],
  projects: readonly Project[],
): string[] {
  return ids.map((id) => projects.find((project) => project.id === id)?.name ?? id);
}
