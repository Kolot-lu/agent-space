import type { DirEntryDto } from "../generated";
import type { DaemonClient } from "./client";
import { CREATE_DIR_TIMEOUT_MS } from "./constants";
import { DaemonError } from "./errors";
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

/**
 * Creates the folder `name` in `parent` on a device (`create_dir`) and lists the new folder.
 * A daemon from before this command never answers, which is said in words.
 */
export async function createDir(client: DaemonClient, parent: string, name: string): Promise<DirListing> {
  const outcome = await client
    .request({ type: "create_dir", parent, name }, CREATE_DIR_TIMEOUT_MS)
    .catch((error: unknown) => {
      if (error instanceof DaemonError && error.kind === "request_timeout") {
        throw new DaemonError(
          "request_timeout",
          "The device did not answer. An older version of KAS there cannot create folders: update it and try again.",
          { cause: error },
        );
      }
      throw error;
    });
  const out = expectOutput(outcome, "dir_listing", "create_dir");
  return { path: out.path, parent: out.parent, entries: out.entries };
}

/** Clones `url` into `into` on a device with that device's own git credentials (`clone_repo`). */
export async function cloneRepo(client: DaemonClient, url: string, into: string): Promise<string> {
  const outcome = await client.request({ type: "clone_repo", url, into });
  return expectOutput(outcome, "cloned_repo", "clone_repo").path;
}
