import { cleanup, signal } from "nsh";
import {
  errorMessage,
  getMemoryStatus,
  getSemanticSearch,
  isEmbedderOff,
  modelInfoOf,
  setSemanticSearch,
  type DaemonClient,
} from "../../api";
import { waitUntilOpen } from "../storage/wait-open";
import { createSemanticSync, loadSemanticSnapshot } from "./controller-sync";
import type {
  BackgroundGate,
  IndexPace,
  EmbedderState,
  MemoryStatus,
  PauseReason,
  ProjectId,
  SemanticModelInfo,
  SemanticSearchStatus,
} from "../../generated";
import { formatPercent } from "./format";
import {
  nextEmbedTurn,
  pauseChipLabel,
  pauseReasonCopy,
  semanticCardKind,
  type EmbedTurn,
  type SemanticCardKind,
} from "./semantic-state";

export type SemanticSearchController = ReturnType<
  typeof createSemanticSearchController
>;

export type SemanticSearchControllerOptions = {
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
  readonly nowMs?: () => number;
};

/**
 * Device-wide semantic-search switch plus per-project index coverage.
 */
export function createSemanticSearchController(
  options: SemanticSearchControllerOptions,
) {
  const memory = signal<MemoryStatus | null>(null);
  const snapshot = signal<SemanticSearchStatus | null>(null);
  const gate = signal<BackgroundGate | null>(null);
  const pace = signal<IndexPace>("throttled");
  const loading = signal(true);
  const loadError = signal<string | null>(null);
  const busy = signal(false);
  const actionError = signal<string | null>(null);
  const confirmOpen = signal(false);
  const keptNote = signal(false);
  const turn = signal<EmbedTurn | null>(null);
  let alive = true;
  const sync = createSemanticSync({
    getProjectId: () => options.getProjectId(),
    memory: () => memory(),
    setMemory: (next) => memory.set(next),
    setGate: (next) => gate.set(next),
    setPace: (next) => pace.set(next),
    applySnapshot,
    reload,
    noteProgress,
  });

  cleanup(() => {
    alive = false;
    sync.dispose();
  });

  function nowMs(): number {
    return options.nowMs?.() ?? Date.now();
  }

  function embedder(): EmbedderState {
    return snapshot()?.embedder ?? memory()?.embedder ?? { state: "disabled" };
  }

  function enabled(): boolean {
    const snap = snapshot();
    if (snap != null) {
      return snap.enabled;
    }
    return !isEmbedderOff(embedder());
  }

  function model(): SemanticModelInfo | null {
    return modelInfoOf(snapshot());
  }

  function vectors(): { embedded: number; total: number } {
    const status = memory();
    return {
      embedded: status?.vectors_embedded ?? 0,
      total: status?.vectors_total ?? 0,
    };
  }

  function noteProgress(project: ProjectId): void {
    const shown = options.getProjectId();
    if (shown != null) {
      turn.set(nextEmbedTurn(turn(), shown, project, nowMs()));
    }
  }

  function waiting(): boolean {
    const current = turn();
    return current != null && current.waiting && current.project === options.getProjectId();
  }

  function kind(): SemanticCardKind {
    const coverage = vectors();
    return semanticCardKind({
      enabled: enabled(),
      embedder: embedder(),
      vectorsEmbedded: coverage.embedded,
      vectorsTotal: coverage.total,
      gate: gate(),
      waiting: waiting(),
    });
  }

  function downloadBytes(): { done: number; total: number } {
    const state = embedder();
    const modelBytes = model()?.download_bytes ?? 0;
    if (state.state === "downloading") {
      return { done: state.done, total: state.total ?? modelBytes };
    }
    return { done: 0, total: modelBytes };
  }

  function downloadPercent(): number {
    const bytes = downloadBytes();
    return formatPercent(bytes.done, bytes.total);
  }

  function pauseReason(): PauseReason | null {
    const current = gate();
    return current?.state === "paused" ? current.reason : null;
  }

  function applySnapshot(next: SemanticSearchStatus): void {
    snapshot.set(next);
    const current = memory();
    if (current != null) {
      memory.set({ ...current, embedder: next.embedder });
    }
    syncPoll();
  }

  function applyMemory(next: MemoryStatus): void {
    memory.set(next);
    const snap = snapshot();
    if (snap != null) {
      snapshot.set({ ...snap, embedder: next.embedder });
    }
    syncPoll();
  }

  async function reload(): Promise<void> {
    const client = options.getClient();
    if (client == null) {
      loadError.set("Daemon unreachable");
      loading.set(false);
      return;
    }
    loading.set(true);
    // Another project starts its own waiting clock.
    if (turn()?.project !== options.getProjectId()) {
      turn.set(null);
    }
    actionError.set(null);
    loadError.set(null);
    try {
      await waitUntilOpen(client, () => alive);
      if (alive) {
        sync.bind(client);
        const loaded = await loadSemanticSnapshot(
          client,
          options.getProjectId(),
        );
        if (alive) {
          if (loaded.memory != null) {
            memory.set(loaded.memory);
          }
          if (loaded.snapshot != null) {
            snapshot.set(loaded.snapshot);
          }
          gate.set(loaded.gate);
          pace.set(loaded.pace);
          syncPoll();
        }
      }
    } catch (caught) {
      if (alive) {
        loadError.set(errorMessage(caught));
      }
    } finally {
      if (alive) {
        loading.set(false);
      }
    }
  }

  function syncPoll(): void {
    if (embedder().state === "downloading") {
      sync.startPoll(refreshEmbedder);
      return;
    }
    sync.stopPoll();
  }

  async function refreshEmbedder(): Promise<void> {
    const client = options.getClient();
    if (client == null || !alive) {
      return;
    }
    try {
      const nextSwitch = await getSemanticSearch(client);
      if (alive) {
        applySnapshot(nextSwitch);
      }
    } catch {
      // Keep the last snapshot while a download poll fails.
    }
  }

  async function turnOn(): Promise<void> {
    await setEnabled(true);
    confirmOpen.set(false);
    keptNote.set(false);
  }

  async function turnOff(): Promise<void> {
    const wasReady = kind() !== "off" && kind() !== "failed" && kind() !== "downloading";
    await setEnabled(false);
    keptNote.set(wasReady);
  }

  async function setEnabled(enabledFlag: boolean): Promise<void> {
    const client = options.getClient();
    if (client == null || busy()) {
      return;
    }
    busy.set(true);
    actionError.set(null);
    try {
      applySnapshot(await setSemanticSearch(client, enabledFlag));
      const projectId = options.getProjectId();
      if (projectId != null) {
        applyMemory(await getMemoryStatus(client, projectId));
      }
    } catch (caught) {
      actionError.set(errorMessage(caught));
    } finally {
      busy.set(false);
    }
  }

  function openConfirm(): void {
    confirmOpen.set(true);
  }

  function closeConfirm(): void {
    confirmOpen.set(false);
  }

  function dispose(): void {
    sync.dispose();
  }

  return {
    memory,
    snapshot,
    gate,
    pace,
    loading,
    loadError,
    busy,
    actionError,
    confirmOpen,
    keptNote,
    nowMs,
    kind,
    enabled,
    embedder,
    model,
    vectors,
    downloadBytes,
    downloadPercent,
    pauseReason,
    pauseCopy: () => {
      const reason = pauseReason();
      return reason == null ? null : pauseReasonCopy(reason);
    },
    pauseChip: () => {
      const reason = pauseReason();
      return reason == null ? null : pauseChipLabel(reason);
    },
    reload,
    openConfirm,
    closeConfirm,
    turnOn,
    turnOff,
    dispose,
  };
}
