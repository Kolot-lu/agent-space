import type {
  AutonomyPolicy,
  AutonomyState,
  ProjectId,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Policy, run state and budget use for a project (`get_autonomy`).
 */
export async function getAutonomy(
  client: DaemonClient,
  project: ProjectId,
): Promise<{
  policy: AutonomyPolicy;
  state: AutonomyState;
  tokensUsed: number;
  minutesUsed: number;
}> {
  const outcome = await client.request({
    type: "get_autonomy",
    project,
  });
  const output = expectOutput(outcome, "autonomy", "get_autonomy");
  return {
    policy: output.policy,
    state: output.state,
    tokensUsed: output.tokens_used,
    minutesUsed: output.minutes_used,
  };
}

/**
 * Replaces the project's autonomy policy (`set_autonomy_policy`).
 */
export async function setAutonomyPolicy(
  client: DaemonClient,
  project: ProjectId,
  policy: AutonomyPolicy,
): Promise<void> {
  const outcome = await client.request({
    type: "set_autonomy_policy",
    project,
    policy,
  });
  expectOutput(outcome, "done", "set_autonomy_policy");
}

/**
 * Pauses autonomy for a project (`pause_autonomy`).
 */
export async function pauseAutonomy(
  client: DaemonClient,
  project: ProjectId,
): Promise<void> {
  const outcome = await client.request({
    type: "pause_autonomy",
    project,
  });
  expectOutput(outcome, "done", "pause_autonomy");
}

/**
 * Resumes autonomy for a project (`resume_autonomy`).
 */
export async function resumeAutonomy(
  client: DaemonClient,
  project: ProjectId,
): Promise<void> {
  const outcome = await client.request({
    type: "resume_autonomy",
    project,
  });
  expectOutput(outcome, "done", "resume_autonomy");
}
