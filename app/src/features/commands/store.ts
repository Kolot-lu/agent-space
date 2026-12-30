import { signal } from "nsh";
import {
  cancelCommand,
  errorMessage,
  getCommandOutput,
  getSystemLoad,
  killCommand,
  listCommands,
  moveCommandToFront,
  onCommandSaved,
  onSystemLoad,
  setCommandLimits,
  type DaemonClient,
} from "../../api";
import type {
  CommandId,
  CommandLimits,
  CommandRun,
  SystemLoad,
  SystemLoadSnapshot,
} from "../../generated";
import { groupCommands, upsertCommandRun } from "./group";

/**
 * Loads commands + system load once, then applies `command_saved` / `system_load`.
 */
export function createCommandsStore() {
  const runs = signal<CommandRun[] | null>(null);
  const load = signal<SystemLoad | null>(null);
  const runningHeavy = signal(0);
  const runningLight = signal(0);
  const limits = signal<CommandLimits | null>(null);
  const queuedCount = signal(0);
  const loading = signal(true);
  const error = signal<string | null>(null);
  const actionError = signal<string | null>(null);
  const openOutputId = signal<CommandId | null>(null);
  const outputLines = signal<Record<string, string[] | undefined>>({});
  const outputLoading = signal<Record<string, boolean | undefined>>({});
  let unsubSaved: (() => void) | null = null;
  let unsubLoad: (() => void) | null = null;
  let clientRef: DaemonClient | null = null;

  function applySnapshot(snapshot: SystemLoadSnapshot): void {
    load.set(snapshot.load);
    runningHeavy.set(snapshot.running_heavy);
    runningLight.set(snapshot.running_light ?? 0);
    limits.set(snapshot.limits);
    queuedCount.set(snapshot.queued);
  }

  function upsertRun(run: CommandRun): void {
    runs.set(upsertCommandRun(runs() ?? [], run));
  }

  function detach(): void {
    unsubSaved?.();
    unsubLoad?.();
    unsubSaved = null;
    unsubLoad = null;
    clientRef = null;
  }

  function attach(client: DaemonClient): void {
    detach();
    clientRef = client;
    unsubSaved = onCommandSaved(client, upsertRun);
    unsubLoad = onSystemLoad(client, (snapshot) => {
      load.set(snapshot.load);
      runningHeavy.set(snapshot.runningHeavy);
      runningLight.set(snapshot.runningLight);
      limits.set(snapshot.limits);
    });
  }

  /** Forgets one device's commands and load before another's are read. */
  function clear(): void {
    detach();
    runs.set(null);
    load.set(null);
    runningHeavy.set(0);
    runningLight.set(0);
    limits.set(null);
    queuedCount.set(0);
    loading.set(true);
    error.set(null);
    actionError.set(null);
    openOutputId.set(null);
    outputLines.set({});
    outputLoading.set({});
  }

  /** Subscribes to events without refetching (harness / already-seeded session). */
  function bindClient(client: DaemonClient): void {
    attach(client);
  }

  async function withClient(
    work: (client: DaemonClient) => Promise<void>,
  ): Promise<void> {
    const client = clientRef;
    if (client == null) {
      actionError.set("daemon unreachable");
      return;
    }
    actionError.set(null);
    try {
      await work(client);
    } catch (err) {
      actionError.set(errorMessage(err));
    }
  }

  async function loadAll(client: DaemonClient): Promise<void> {
    attach(client);
    loading.set(true);
    error.set(null);
    try {
      const [commands, snapshot] = await Promise.all([
        listCommands(client, { includeFinished: true }),
        getSystemLoad(client),
      ]);
      if (clientRef !== client) {
        return;
      }
      runs.set(commands);
      applySnapshot(snapshot);
      error.set(null);
    } catch (err) {
      if (clientRef !== client) {
        return;
      }
      runs.set(null);
      error.set(errorMessage(err));
    } finally {
      loading.set(false);
    }
  }

  /**
   * Reads the run list again without the loading state. An event the link dropped cannot
   * leave a run "Running" for good: the screen opening and the window coming back call this.
   * A failed read keeps what is shown.
   */
  async function refresh(): Promise<void> {
    const client = clientRef;
    if (client == null) {
      return;
    }
    try {
      const commands = await listCommands(client, { includeFinished: true });
      if (clientRef === client) {
        runs.set(commands);
      }
    } catch {
      // The next event, open or focus tries again.
    }
  }

  function groups() {
    return groupCommands(runs() ?? []);
  }

  async function runNext(id: CommandId): Promise<void> {
    await withClient((client) => moveCommandToFront(client, id));
  }

  async function cancel(id: CommandId): Promise<void> {
    await withClient(async (client) => {
      upsertRun(await cancelCommand(client, id));
    });
  }

  async function kill(id: CommandId, reason?: string): Promise<void> {
    await withClient(async (client) => {
      upsertRun(await killCommand(client, id, reason));
    });
  }

  async function setLimits(next: CommandLimits): Promise<void> {
    await withClient(async (client) => {
      await setCommandLimits(client, next);
      applySnapshot(await getSystemLoad(client));
    });
  }

  async function setHeavyCap(heavyCap: number): Promise<void> {
    const current = limits();
    if (current == null) {
      actionError.set("daemon unreachable");
      return;
    }
    await setLimits({ ...current, heavy_cap: heavyCap });
  }

  async function toggleOutput(id: CommandId): Promise<void> {
    if (openOutputId() === id) {
      openOutputId.set(null);
      return;
    }
    openOutputId.set(id);
    if (outputLines()[id] != null) {
      return;
    }
    await withClient(async (client) => {
      outputLoading.set({ ...outputLoading(), [id]: true });
      try {
        const lines = await getCommandOutput(client, id, 200);
        outputLines.set({ ...outputLines(), [id]: lines });
      } finally {
        outputLoading.set({ ...outputLoading(), [id]: false });
      }
    });
  }

  function seed(input: {
    readonly runs: CommandRun[];
    readonly snapshot: SystemLoadSnapshot;
  }): void {
    runs.set(input.runs);
    applySnapshot(input.snapshot);
    loading.set(false);
    error.set(null);
  }

  function seedOutput(id: CommandId, lines: readonly string[]): void {
    outputLines.set({ ...outputLines(), [id]: [...lines] });
    openOutputId.set(id);
  }

  return {
    runs,
    load,
    runningHeavy,
    runningLight,
    limits,
    queuedCount,
    loading,
    error,
    actionError,
    openOutputId,
    outputLines,
    outputLoading,
    groups,
    loadAll,
    refresh,
    bindClient,
    clear,
    detach,
    runNext,
    cancel,
    kill,
    setLimits,
    setHeavyCap,
    toggleOutput,
    seed,
    seedOutput,
  };
}

export type CommandsStore = ReturnType<typeof createCommandsStore>;
