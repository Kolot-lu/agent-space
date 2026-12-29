import { signal } from "nsh";
import {
  errorMessage,
  onProviderInstallProgress,
  onProviderStateChanged,
  providerCancelInstall,
  providerInstall,
  providerRemove,
  providerSetApiKey,
  providerSignIn,
  providerSignInCancel,
  providerSignInReopen,
  providerSignOut,
  providerSignOutEverywhere,
  providerStatuses,
  providerUpdate,
  providerUseBinary,
  listModels,
  type DaemonClient,
} from "../../api";
import type { InstallProgress, ModelOption, ProviderSetupStatus } from "../../generated";
import { modelPrimaryTitle } from "../settings/model-catalog";

export type ProviderAction =
  | "install"
  | "cancel_install"
  | "use_binary"
  | "sign_in"
  | "sign_in_reopen"
  | "sign_in_cancel"
  | "set_api_key"
  | "update"
  | "remove"
  | "reinstall"
  | "sign_out"
  | "switch_account";

/** What an Update came to, for a plain note under the card. */
export type UpdateNotice = {
  /** `latest`: nothing newer exists. `updated`: a newer version was installed. */
  readonly kind: "latest" | "updated";
  readonly version: string | undefined;
};

type Sig<T> = {
  (): T;
  set: (value: T) => void;
};

/**
 * Loads `provider_statuses` once, then applies push events. One action in flight per provider.
 */
export function createProviderSetupStore(options: { readonly onLoaded?: () => void } = {}) {
  const statuses = signal<ProviderSetupStatus[] | null>(null);
  const loading = signal(true);
  const error = signal<string | null>(null);
  const busy = signal<Record<string, ProviderAction | undefined>>({});
  const actionError = signal<Record<string, string | undefined>>({});
  const updateNotice = signal<Record<string, UpdateNotice | undefined>>({});
  /** Providers whose update is downloading, with the version they had when it started. */
  const updating = new Map<string, string | undefined>();
  let unsubState: (() => void) | null = null;
  let unsubProgress: (() => void) | null = null;
  const models = signal<Record<string, readonly string[]>>({});
  const modelsRequested = new Set<string>();
  let clientRef: DaemonClient | null = null;

  function setBusy(provider: string, action: ProviderAction | undefined): void {
    busy.set({ ...busy(), [provider]: action });
  }

  function setActionError(provider: string, message: string | undefined): void {
    actionError.set({ ...actionError(), [provider]: message });
  }

  function setUpdateNotice(provider: string, notice: UpdateNotice | undefined): void {
    updateNotice.set({ ...updateNotice(), [provider]: notice });
  }

  /** An update that was downloading has ended: say what it came to (a problem speaks for itself). */
  function finishUpdate(status: ProviderSetupStatus): void {
    if (!updating.has(status.provider) || status.state === "installing") {
      return;
    }
    const before = updating.get(status.provider);
    updating.delete(status.provider);
    if (status.state === "problem") {
      return;
    }
    const kind = status.version != null && status.version !== before ? "updated" : "latest";
    setUpdateNotice(status.provider, { kind, version: status.version });
  }

  /** Ready providers list their models; fetched once per provider, never for other states. */
  function loadModelsFor(row: ProviderSetupStatus): void {
    const client = clientRef;
    if (client == null || row.state !== "ready" || modelsRequested.has(row.provider)) {
      return;
    }
    modelsRequested.add(row.provider);
    void listModels(client, row.provider).then(
      (list: ModelOption[]) => {
        const titles = [...new Set(list.map((model) => modelPrimaryTitle(model)))];
        models.set({ ...models(), [row.provider]: titles });
      },
      () => modelsRequested.delete(row.provider),
    );
  }

  function upsertStatus(next: ProviderSetupStatus): void {
    loadModelsFor(next);
    const current = statuses() ?? [];
    const index = current.findIndex((row) => row.provider === next.provider);
    if (index < 0) {
      statuses.set([...current, next]);
      return;
    }
    const copy = current.slice();
    copy[index] = next;
    statuses.set(copy);
  }

  function applyInstallProgress(provider: string, progress: InstallProgress): void {
    const current = statuses() ?? [];
    const index = current.findIndex((row) => row.provider === provider);
    if (index < 0) {
      return;
    }
    const row = current[index]!;
    const copy = current.slice();
    copy[index] = { ...row, state: "installing", install: progress };
    statuses.set(copy);
  }

  function detach(): void {
    unsubState?.();
    unsubProgress?.();
    unsubState = null;
    unsubProgress = null;
    clientRef = null;
  }

  /** Forgets one device's providers before another's are read. */
  function clear(): void {
    detach();
    statuses.set(null);
    loading.set(true);
    error.set(null);
    busy.set({});
    actionError.set({});
    updateNotice.set({});
    updating.clear();
    models.set({});
    modelsRequested.clear();
  }

  function attach(client: DaemonClient): void {
    detach();
    clientRef = client;
    unsubState = onProviderStateChanged(client, (status) => {
      upsertStatus(status);
      finishUpdate(status);
      setBusy(status.provider, undefined);
    });
    unsubProgress = onProviderInstallProgress(client, (provider, progress) => {
      applyInstallProgress(provider, progress);
    });
  }

  async function load(client: DaemonClient): Promise<void> {
    attach(client);
    loading.set(true);
    error.set(null);
    try {
      const next = await providerStatuses(client);
      statuses.set(next);
      next.forEach(loadModelsFor);
      error.set(null);
    } catch (err) {
      statuses.set(null);
      error.set(errorMessage(err));
    } finally {
      loading.set(false);
      options.onLoaded?.();
    }
  }

  async function runAction(
    provider: string,
    action: ProviderAction,
    work: (client: DaemonClient) => Promise<ProviderSetupStatus>,
  ): Promise<ProviderSetupStatus | null> {
    const client = clientRef;
    if (client == null) {
      setActionError(provider, "daemon unreachable");
      return null;
    }
    if (busy()[provider] != null) {
      return null;
    }
    setBusy(provider, action);
    setActionError(provider, undefined);
    setUpdateNotice(provider, undefined);
    updating.delete(provider);
    try {
      const status = await work(client);
      upsertStatus(status);
      return status;
    } catch (err) {
      setActionError(provider, errorMessage(err));
      return null;
    } finally {
      setBusy(provider, undefined);
    }
  }

  function install(provider: string): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "install", (client) => providerInstall(client, provider));
  }

  function cancelInstall(provider: string): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "cancel_install", (client) =>
      providerCancelInstall(client, provider),
    );
  }

  function useBinary(provider: string, path: string): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "use_binary", (client) =>
      providerUseBinary(client, provider, path),
    );
  }

  function signIn(provider: string): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "sign_in", (client) => providerSignIn(client, provider));
  }

  function signInReopen(provider: string): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "sign_in_reopen", (client) =>
      providerSignInReopen(client, provider),
    );
  }

  function signInCancel(provider: string): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "sign_in_cancel", (client) =>
      providerSignInCancel(client, provider),
    );
  }

  function setApiKey(
    provider: string,
    key: string,
  ): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "set_api_key", (client) =>
      providerSetApiKey(client, provider, key),
    );
  }

  /**
   * Updates to the latest version. The daemon downloads nothing when the copy is current and
   * then answers with a status that is not `installing`; the result shows as a note.
   */
  async function update(provider: string): Promise<ProviderSetupStatus | null> {
    const before = statusOf(provider)?.version;
    const status = await runAction(provider, "update", (client) =>
      providerUpdate(client, provider),
    );
    if (status == null) {
      return null;
    }
    if (status.state === "installing") {
      updating.set(provider, before);
    } else {
      setUpdateNotice(provider, { kind: "latest", version: status.version ?? before });
    }
    return status;
  }

  function remove(provider: string): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "remove", (client) => providerRemove(client, provider));
  }

  /** Removes the app-managed copy, then installs it again. */
  function reinstall(provider: string): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "reinstall", async (client) => {
      await providerRemove(client, provider);
      return providerInstall(client, provider);
    });
  }

  /** Subscription: CLI logout. API key: forget the stored key. */
  function signOut(provider: string): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "sign_out", (client) =>
      statusOf(provider)?.auth === "api_key"
        ? providerSignOut(client, provider)
        : providerSignOutEverywhere(client, provider),
    );
  }

  /** Signs the current account out, then starts a fresh browser sign-in. */
  function switchAccount(provider: string): Promise<ProviderSetupStatus | null> {
    return runAction(provider, "switch_account", async (client) => {
      await providerSignOutEverywhere(client, provider);
      return providerSignIn(client, provider);
    });
  }

  /** Model titles of a ready provider; empty until the daemon has answered. */
  function modelsOf(provider: string): readonly string[] {
    return models()[provider] ?? [];
  }

  function statusOf(provider: string): ProviderSetupStatus | null {
    return statuses()?.find((row) => row.provider === provider) ?? null;
  }

  /** Seed statuses without a daemon (gallery / harness). */
  function seed(next: ProviderSetupStatus[]): void {
    statuses.set(next);
    loading.set(false);
    error.set(null);
  }

  return {
    statuses: statuses as Sig<ProviderSetupStatus[] | null>,
    loading: loading as Sig<boolean>,
    error: error as Sig<string | null>,
    busy: busy as Sig<Record<string, ProviderAction | undefined>>,
    actionError: actionError as Sig<Record<string, string | undefined>>,
    updateNotice: updateNotice as Sig<Record<string, UpdateNotice | undefined>>,
    load,
    clear,
    detach,
    install,
    cancelInstall,
    useBinary,
    signIn,
    signInReopen,
    signInCancel,
    setApiKey,
    update,
    remove,
    reinstall,
    signOut,
    switchAccount,
    statusOf,
    modelsOf,
    seed,
    upsertStatus,
    applyInstallProgress,
  };
}

export type ProviderSetupStore = ReturnType<typeof createProviderSetupStore>;
