import { signal } from "nsh";
import {
  browseDirs,
  cloneRepo,
  errorMessage,
  type DaemonClient,
  type DirListing,
} from "../../../api";

export type RemoteBrowserMode = "browse" | "clone";

/**
 * Folder choice on a remote device: browse its directories (`browse_dirs`) or
 * clone a repo there (`clone_repo`). The local folder picker is never used.
 */
export function createRemoteBrowser(options: {
  readonly client: () => DaemonClient | null;
  /** A folder on the device was chosen (browsed or cloned). */
  readonly onChosen: (path: string) => void | Promise<void>;
}) {
  const mode = signal<RemoteBrowserMode>("browse");
  const listing = signal<DirListing | null>(null);
  const loading = signal(false);
  const error = signal<string | null>(null);
  const cloneUrl = signal("");
  const cloneName = signal("");

  async function open(path?: string): Promise<void> {
    const client = options.client();
    if (client == null) {
      error.set("The device is not connected.");
      return;
    }
    loading.set(true);
    error.set(null);
    try {
      listing.set(await browseDirs(client, path));
    } catch (caught) {
      error.set(errorMessage(caught));
    } finally {
      loading.set(false);
    }
  }

  async function useCurrent(): Promise<void> {
    const current = listing();
    if (current != null) {
      await options.onChosen(current.path);
    }
  }

  async function clone(): Promise<void> {
    const client = options.client();
    const current = listing();
    const url = cloneUrl().trim();
    const name = cloneName().trim() !== "" ? cloneName().trim() : nameFromUrl(url);
    if (client == null || current == null || url === "" || name === "") {
      error.set("Enter the repository URL.");
      return;
    }
    loading.set(true);
    error.set(null);
    try {
      const path = await cloneRepo(client, url, `${current.path.replace(/\/+$/, "")}/${name}`);
      await options.onChosen(path);
    } catch (caught) {
      error.set(errorMessage(caught));
    } finally {
      loading.set(false);
    }
  }

  return { mode, listing, loading, error, cloneUrl, cloneName, open, useCurrent, clone };
}

export type RemoteBrowser = ReturnType<typeof createRemoteBrowser>;

/** Folder name a clone defaults to: the last URL segment without `.git`. */
export function nameFromUrl(url: string): string {
  const last = url.trim().replace(/[/\\]+$/, "").split(/[/:\\]/).pop() ?? "";
  return last.replace(/\.git$/, "");
}
