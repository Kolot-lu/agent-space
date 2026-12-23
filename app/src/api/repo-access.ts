import type { Project, ProjectId, RepoAccess, RepoId } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Sets one role's access to a repository (`set_repo_access`).
 */
export async function setRepoAccess(
  client: DaemonClient,
  project: ProjectId,
  repo: RepoId,
  role: string,
  access: RepoAccess,
): Promise<Project> {
  const outcome = await client.request({
    type: "set_repo_access",
    project,
    repo,
    role,
    access,
  });
  return expectOutput(outcome, "project", "set_repo_access").project;
}
