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

/**
 * Forgets the role's choice on a repository, so the default applies (`reset_repo_access`).
 */
export async function resetRepoAccess(
  client: DaemonClient,
  project: ProjectId,
  repo: RepoId,
  role: string,
): Promise<Project> {
  const outcome = await client.request({ type: "reset_repo_access", project, repo, role });
  return expectOutput(outcome, "project", "reset_repo_access").project;
}
