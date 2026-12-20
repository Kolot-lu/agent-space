import type { Signal } from "nsh";
import {
  defaultCollapsedIds,
  errorMessage,
  getPlanLayout,
  getPlanNode,
  getPlanOverview,
  mapPlanNodes,
  onPlanChanged,
  type DaemonClient,
  type PlanMapNode,
} from "../../api";
import type {
  NodeBox,
  NodeDetail,
  PlanEdge,
  PlanNodeId,
  PlanOverview,
  ProjectId,
} from "../../generated";
import { waitUntilOpen } from "../storage/wait-open";
import { emptyLiveMarks, noteArrivals, type LiveMarks } from "./plan-live";

export type PlanLoadState = {
  readonly overview: Signal<PlanOverview | null>;
  readonly nodes: Signal<PlanMapNode[]>;
  readonly edges: Signal<PlanEdge[]>;
  readonly collapsed: Signal<PlanNodeId[]>;
  readonly collapsedReady: Signal<boolean>;
  readonly selectedId: Signal<PlanNodeId | null>;
  readonly panelOpen: Signal<boolean>;
  readonly detail: Signal<NodeDetail | null>;
  readonly phaseId: Signal<string | null>;
  readonly live: Signal<LiveMarks>;
  readonly loading: Signal<boolean>;
  readonly loadError: Signal<string | null>;
  readonly nowTick: Signal<number>;
};

/**
 * Fetches overview + layout, keeps live marks, and refetches on `plan_changed`.
 */
export function createPlanLoader(options: {
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
  readonly nowMs: () => number;
  readonly alive: () => boolean;
  readonly state: PlanLoadState;
  readonly onFirstLayout: () => void;
  readonly refreshPhaseDim: () => Promise<void>;
  readonly afterReload?: () => Promise<void>;
}): {
  reload: (opts?: { keepView?: boolean }) => Promise<void>;
  loadDetail: (id: PlanNodeId) => Promise<void>;
  dispose: () => void;
} {
  let knownIds = new Set<string>();
  let unsub: (() => void) | null = null;
  let loadedOnce = false;
  let hideTimer: ReturnType<typeof setTimeout> | null = null;
  const { state } = options;

  function bind(): void {
    const client = options.getClient();
    if (client == null || unsub != null) {
      return;
    }
    unsub = onPlanChanged(client, (project) => {
      if (project === options.getProjectId()) {
        void reload({ keepView: true });
      }
    });
  }

  function scheduleHide(): void {
    state.nowTick.update((n) => n + 1);
    if (hideTimer != null) {
      clearTimeout(hideTimer);
    }
    hideTimer = setTimeout(() => {
      state.nowTick.update((n) => n + 1);
    }, 10_000);
  }

  function applyOverview(
    next: PlanOverview,
    boxes: readonly NodeBox[],
    keepView: boolean,
  ): void {
    const mapped = mapPlanNodes(next.nodes, boxes);
    state.live.set(noteArrivals(knownIds, mapped, options.nowMs(), state.live()));
    knownIds = new Set(next.nodes.map((view) => view.node.id));
    state.overview.set(next);
    state.nodes.set(mapped);
    state.edges.set(next.edges);
    scheduleHide();
    if (!keepView) {
      options.onFirstLayout();
    }
  }

  async function reload(opts?: { keepView?: boolean }): Promise<void> {
    const client = options.getClient();
    const projectId = options.getProjectId();
    if (client == null || projectId == null) {
      return;
    }
    bind();
    if (!loadedOnce) {
      state.loading.set(true);
    }
    try {
      await waitUntilOpen(client, options.alive);
      if (!options.alive()) {
        return;
      }
      const nextOverview = await getPlanOverview(client, projectId);
      if (!options.alive()) {
        return;
      }
      if (!state.collapsedReady()) {
        state.collapsed.set(defaultCollapsedIds(nextOverview.nodes));
        state.collapsedReady.set(true);
      }
      const layout = await getPlanLayout(client, projectId, state.collapsed());
      if (!options.alive()) {
        return;
      }
      applyOverview(nextOverview, layout.boxes, opts?.keepView === true);
      state.loadError.set(null);
      if (state.phaseId() != null) {
        await options.refreshPhaseDim();
      }
      if (state.selectedId() != null && state.panelOpen()) {
        await loadDetail(state.selectedId()!);
      }
      if (options.afterReload != null) {
        await options.afterReload();
      }
    } catch (error) {
      if (options.alive()) {
        state.loadError.set(errorMessage(error));
      }
    } finally {
      if (options.alive()) {
        loadedOnce = true;
        state.loading.set(false);
      }
    }
  }

  async function loadDetail(id: PlanNodeId): Promise<void> {
    const client = options.getClient();
    const projectId = options.getProjectId();
    if (client == null || projectId == null) {
      return;
    }
    try {
      const next = await getPlanNode(client, projectId, id);
      if (options.alive() && state.selectedId() === id) {
        state.detail.set(next);
      }
    } catch (error) {
      if (options.alive()) {
        state.loadError.set(errorMessage(error));
      }
    }
  }

  return {
    reload,
    loadDetail,
    dispose: () => {
      unsub?.();
      if (hideTimer != null) {
        clearTimeout(hideTimer);
      }
    },
  };
}
