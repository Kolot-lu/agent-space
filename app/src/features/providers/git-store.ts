import { signal } from "nsh";
import {
  errorMessage,
  getGitSetup,
  installGit,
  setGitIdentity,
  type DaemonClient,
} from "../../api";
import type { GitSetupDto } from "../../generated";
import { identityIsValid, validateGitIdentity, type GitIdentityErrors } from "./git-card-state";

/** How often the card re-reads git while Apple's installer is open. */
const POLL_MS = 3000;

/**
 * State of the git card: what `get_git_setup` last said and what the user is doing about it.
 * One action at a time; every action ends by re-reading the real state.
 */
export function createGitSetupStore(
  options: {
    readonly pollMs?: number;
    /** Starts on this answer with no daemon (harnesses and tests). */
    readonly initial?: GitSetupDto;
  } = {},
) {
  const setup = signal<GitSetupDto | null>(options.initial ?? null);
  const loading = signal(options.initial == null);
  const installing = signal(false);
  const skipped = signal(false);
  const editing = signal(false);
  const saving = signal(false);
  const error = signal<string | null>(null);
  const fieldErrors = signal<GitIdentityErrors>({});
  let clientRef: DaemonClient | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;
  const pollMs = options.pollMs ?? POLL_MS;

  function stopPolling(): void {
    if (timer != null) {
      clearTimeout(timer);
      timer = null;
    }
  }

  /** Reads git again; a failed read keeps the last answer and shows the error. */
  async function read(client: DaemonClient): Promise<void> {
    try {
      const next = await getGitSetup(client);
      if (clientRef !== client) {
        return;
      }
      setup.set(next);
      error.set(null);
    } catch (cause) {
      if (clientRef !== client) {
        return;
      }
      error.set(errorMessage(cause));
    }
    loading.set(false);
  }

  function poll(client: DaemonClient): void {
    stopPolling();
    timer = setTimeout(() => {
      timer = null;
      void read(client).then(() => {
        if (!installing()) {
          return;
        }
        if (setup()?.installed === true) {
          installing.set(false);
        } else {
          poll(client);
        }
      });
    }, pollMs);
  }

  async function load(client: DaemonClient): Promise<void> {
    clientRef = client;
    loading.set(true);
    await read(client);
  }

  /** "Check again": re-reads git, and leaves "Installing" when git is there. */
  async function refresh(): Promise<void> {
    const client = clientRef;
    if (client == null) {
      return;
    }
    await read(client);
    if (setup()?.installed === true) {
      installing.set(false);
      stopPolling();
    }
  }

  /** macOS returns at once and the card polls; Windows returns when winget is done. */
  async function install(): Promise<void> {
    const client = clientRef;
    if (client == null || installing()) {
      return;
    }
    skipped.set(false);
    error.set(null);
    installing.set(true);
    try {
      setup.set(await installGit(client));
    } catch (cause) {
      installing.set(false);
      error.set(errorMessage(cause));
      return;
    }
    if (setup()?.installed === true) {
      installing.set(false);
    } else if (setup()?.install.kind === "installer") {
      poll(client);
    } else {
      installing.set(false);
    }
  }

  /** Stops waiting for the installer; the card goes back to "Not installed". */
  function cancelInstall(): void {
    stopPolling();
    installing.set(false);
  }

  /** Validates, then saves the global identity. Resolves true when it was saved. */
  async function save(name: string, email: string): Promise<boolean> {
    const client = clientRef;
    const errors = validateGitIdentity(name, email);
    fieldErrors.set(errors);
    if (client == null || saving() || !identityIsValid(errors)) {
      return false;
    }
    saving.set(true);
    error.set(null);
    try {
      setup.set(await setGitIdentity(client, name.trim(), email.trim()));
      editing.set(false);
      return true;
    } catch (cause) {
      error.set(errorMessage(cause));
      return false;
    } finally {
      saving.set(false);
    }
  }

  function detach(): void {
    stopPolling();
    clientRef = null;
  }

  /** Forgets one device's git before another's is read. */
  function clear(): void {
    detach();
    setup.set(null);
    loading.set(true);
    installing.set(false);
    editing.set(false);
    error.set(null);
    fieldErrors.set({});
  }

  return {
    clear,
    setup,
    loading,
    installing,
    skipped,
    editing,
    saving,
    error,
    fieldErrors,
    load,
    refresh,
    install,
    cancelInstall,
    save,
    detach,
    skip: () => skipped.set(true),
    unskip: () => skipped.set(false),
    edit: () => editing.set(true),
    cancelEdit: () => {
      editing.set(false);
      fieldErrors.set({});
    },
  };
}

export type GitSetupStore = ReturnType<typeof createGitSetupStore>;
