import type { DirEntryDto } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

export type DirListing = {
  readonly path: string;
  readonly parent?: string;
  readonly entries: DirEntryDto[];
};

/** Lists the directories under `path` (default: the daemon user's home) on a device (`browse_dirs`). */
export async function browseDirs(client: DaemonClient, path?: string): Promise<DirListing> {
  const outcome = await client.request({
    type: "browse_dirs",
    ...(path != null ? { path } : {}),
  });
  const out = expectOutput(outcome, "dir_listing", "browse_dirs");
  return { path: out.path, parent: out.parent, entries: out.entries };
}

/** Clones `url` into `into` on a device with that device's own git credentials (`clone_repo`). */
export async function cloneRepo(client: DaemonClient, url: string, into: string): Promise<string> {
  const outcome = await client.request({ type: "clone_repo", url, into });
  return expectOutput(outcome, "cloned_repo", "clone_repo").path;
}
