import type { ProjectId } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Tracked files of the project's primary repository matching `query`, best
 * match first (`list_repo_files`). The daemon caps `limit`.
 */
export async function listRepoFiles(
  client: DaemonClient,
  project: ProjectId,
  query: string,
  limit?: number,
): Promise<string[]> {
  const outcome = await client.request({
    type: "list_repo_files",
    project,
    ...(query !== "" ? { query } : {}),
    ...(limit != null ? { limit } : {}),
  });
  return expectOutput(outcome, "repo_files", "list_repo_files").paths;
}
