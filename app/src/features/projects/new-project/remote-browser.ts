import { signal } from "nsh";
import {
  browseDirs,
  cloneRepo,
  createDir,
  errorMessage,
  type DaemonClient,
  type DirListing,
} from "../../../api";

export type RemoteBrowserMode = "browse" | "clone";

/**
 * Folder choice on a remote device: browse its directories (`browse_dirs`) or
 * clone a repo there (`clone_repo`); new folders are made there too (`create_dir`).
 * The local folder picker is never used.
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
  /** The name field for a new folder is open. */
  const naming = signal(false);
  const folderName = signal("");

  function startFolder(): void {
    folderName.set("");
    error.set(null);
    naming.set(true);
  }

  function cancelFolder(): void {
    error.set(null);
    naming.set(false);
  }

  async function createFolder(): Promise<void> {
    const client = options.client();
    const current = listing();
    const name = folderName().trim();
    if (loading()) {
      return;
    }
    if (client == null) {
      error.set("The device is not connected.");
      return;
    }
    if (current == null || name === "") {
      error.set("Enter a folder name.");
      return;
    }
    loading.set(true);
    error.set(null);
    try {
      listing.set(await createDir(client, current.path, name));
      naming.set(false);
    } catch (caught) {
      error.set(errorMessage(caught));
    } finally {
      loading.set(false);
    }
  }

  async function open(path?: string): Promise<void> {
    const client = options.client();
    if (client == null) {
      error.set("The device is not connected.");
      return;
    }
    naming.set(false);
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

  return {
    mode,
    listing,
    loading,
    error,
    cloneUrl,
    cloneName,
    naming,
    folderName,
    open,
    useCurrent,
    clone,
    startFolder,
    cancelFolder,
    createFolder,
  };
}

export type RemoteBrowser = ReturnType<typeof createRemoteBrowser>;

/** Folder name a clone defaults to: the last URL segment without `.git`. */
export function nameFromUrl(url: string): string {
  const last = url.trim().replace(/[/\\]+$/, "").split(/[/:\\]/).pop() ?? "";
  return last.replace(/\.git$/, "");
}
