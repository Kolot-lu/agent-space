import { cleanup, signal, untracked } from "nsh";
import {
  errorMessage,
  getResources,
  onResourcesChanged,
  setDeviceProfile,
  setFastIndexing,
  setLightLane,
  useAutomaticLimits,
  type DaemonClient,
} from "../../api";
import { waitUntilOpen } from "../storage/wait-open";
import type {
  CommandLimits,
  DeviceProfile,
  ResourceView,
} from "../../generated";
import { profileToastText } from "./resources-copy";

export type ResourcesProfileController = ReturnType<
  typeof createResourcesProfileController
>;

export type ResourcesProfileOptions = {
  readonly getClient: () => DaemonClient | null;
  readonly onLimits?: (limits: CommandLimits) => void;
};

type UndoTarget = {
  readonly source: ResourceView["budget"]["source"];
  readonly profile: DeviceProfile;
};

/**
 * Loads the resource view, applies `resources_changed`, and sends profile commands.
 */
export function createResourcesProfileController(
  options: ResourcesProfileOptions,
) {
  const view = signal<ResourceView | null>(null);
  const loading = signal(false);
  const loadError = signal<string | null>(null);
  const actionError = signal<string | null>(null);
  const busy = signal(false);
  const toast = signal<string | null>(null);
  let undo: UndoTarget | null = null;
  let unsub: (() => void) | null = null;
  let generation = 0;

  cleanup(() => {
    unsub?.();
    unsub = null;
  });

  function apply(next: ResourceView): void {
    view.set(next);
    loadError.set(null);
    options.onLimits?.(next.limits);
  }

  function bindEvents(): void {
    unsub?.();
    unsub = null;
    const client = options.getClient();
    if (client == null) {
      return;
    }
    unsub = onResourcesChanged(client, apply);
  }

  async function reload(): Promise<void> {
    const client = options.getClient();
    if (client == null) {
      loading.set(false);
      return;
    }
    const ticket = ++generation;
    loading.set(untracked(() => view()) == null);
    try {
      await waitUntilOpen(client);
      if (ticket !== generation) {
        return;
      }
      const next = await getResources(client);
      if (ticket === generation) {
        apply(next);
      }
    } catch (caught) {
      if (ticket === generation) {
        loadError.set(errorMessage(caught));
      }
    } finally {
      if (ticket === generation) {
        loading.set(false);
      }
    }
  }

  async function run(
    work: (client: DaemonClient) => Promise<ResourceView>,
  ): Promise<ResourceView | null> {
    const client = options.getClient();
    if (client == null) {
      actionError.set("daemon unreachable");
      return null;
    }
    busy.set(true);
    actionError.set(null);
    try {
      await waitUntilOpen(client);
      const next = await work(client);
      apply(next);
      return next;
    } catch (caught) {
      actionError.set(errorMessage(caught));
      return null;
    } finally {
      busy.set(false);
    }
  }

  async function chooseProfile(profile: DeviceProfile): Promise<void> {
    const current = view();
    if (current == null || current.budget.profile === profile || busy()) {
      return;
    }
    undo = {
      source: current.budget.source,
      profile: current.budget.profile,
    };
    const next = await run((client) => setDeviceProfile(client, profile));
    if (next != null) {
      toast.set(profileToastText(profile));
    }
  }

  async function useDetected(): Promise<void> {
    if (busy()) {
      return;
    }
    toast.set(null);
    undo = null;
    await run((client) => setDeviceProfile(client, null));
  }

  async function undoProfile(): Promise<void> {
    const target = undo;
    toast.set(null);
    undo = null;
    if (target == null) {
      return;
    }
    const profile = target.source === "detected" ? null : target.profile;
    await run((client) => setDeviceProfile(client, profile));
  }

  async function useAutomatic(): Promise<void> {
    if (busy()) {
      return;
    }
    await run((client) => useAutomaticLimits(client));
  }

  async function chooseFastIndexing(enabled: boolean): Promise<void> {
    if (busy() || view()?.fast_indexing === enabled) {
      return;
    }
    await run((client) => setFastIndexing(client, enabled));
  }

  async function chooseLightLane(enabled: boolean): Promise<void> {
    if (busy() || view()?.light_lane === enabled) {
      return;
    }
    await run((client) => setLightLane(client, enabled));
  }

  function hideToast(): void {
    toast.set(null);
    undo = null;
  }

  return {
    view,
    loading,
    loadError,
    actionError,
    busy,
    toast,
    bindEvents,
    reload,
    chooseProfile,
    useDetected,
    undoProfile,
    useAutomatic,
    chooseFastIndexing,
    chooseLightLane,
    hideToast,
  };
}
