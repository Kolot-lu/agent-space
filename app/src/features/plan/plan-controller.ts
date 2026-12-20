import { cleanup, signal } from "nsh";
import { type DaemonClient, type PlanMapNode } from "../../api";
import type {
  NodeDetail,
  NodeView,
  PhaseId,
  PlanEdge,
  PlanNodeId,
  PlanOverview,
  ProjectId,
} from "../../generated";
import {
  activeNewIds,
  emptyLiveMarks,
  liveBannerText,
  liveBannerVisible,
  type LiveMarks,
} from "./plan-live";
import { createPlanLoader } from "./plan-load";
import { dimmedIdsForPhase } from "./plan-phase";
import { createPlanPhaseExpand } from "./plan-phase-expand";
import { orderedPlanPhases } from "./plan-phase-list";
import { childCountOf } from "./plan-tree";
import {
  fittedViewport,
  revealNode,
  rootViewport,
  zoomedViewport,
} from "./plan-view";
import type { Viewport } from "./viewport";
export type PlanController = ReturnType<typeof createPlanController>;
export type PlanControllerOptions = {
  readonly getClient: () => DaemonClient | null;
  readonly getProjectId: () => ProjectId | null;
  readonly nowMs?: () => number;
};
/** Plan overview, layout, selection, collapse, phases and viewport. */
export function createPlanController(options: PlanControllerOptions) {
  const overview = signal<PlanOverview | null>(null);
  const nodes = signal<PlanMapNode[]>([]);
  const edges = signal<PlanEdge[]>([]);
  const collapsed = signal<PlanNodeId[]>([]);
  const collapsedReady = signal(false);
  const viewport = signal<Viewport>({ x: 40, y: 40, zoom: 1 });
  const viewSize = signal({ width: 800, height: 600 });
  const selectedId = signal<PlanNodeId | null>(null);
  const focusedId = signal<PlanNodeId | null>(null);
  const detail = signal<NodeDetail | null>(null);
  const panelOpen = signal(false);
  const phaseId = signal<string | null>(null);
  const dimmedIds = signal<ReadonlySet<string>>(new Set());
  const live = signal<LiveMarks>(emptyLiveMarks());
  const loading = signal(true);
  const loadError = signal<string | null>(null);
  const nowTick = signal(0);
  let alive = true;
  let focusedOnce = false;
  let userMoved = false;

  function nowMs(): number {
    return options.nowMs?.() ?? Date.now();
  }

  function views(): readonly NodeView[] {
    return overview()?.nodes ?? [];
  }

  async function refreshPhaseDim(): Promise<void> {
    const client = options.getClient();
    const projectId = options.getProjectId();
    const id = phaseId();
    if (client == null || projectId == null || id == null) {
      return;
    }
    dimmedIds.set(
      await dimmedIdsForPhase({
        client,
        projectId,
        phaseId: id,
        views: views(),
        visibleIds: nodes().map((node) => node.id),
      }),
    );
  }

  const expansion = createPlanPhaseExpand({
    getClient: options.getClient,
    getProjectId: options.getProjectId,
    alive: () => alive,
  });

  const loader = createPlanLoader({
    getClient: options.getClient,
    getProjectId: options.getProjectId,
    nowMs,
    alive: () => alive,
    state: {
      overview,
      nodes,
      edges,
      collapsed,
      collapsedReady,
      selectedId,
      panelOpen,
      detail,
      phaseId,
      live,
      loading,
      loadError,
      nowTick,
    },
    onFirstLayout: () => {
      if (!focusedOnce) {
        focusRoot();
      }
    },
    refreshPhaseDim,
    afterReload: async () => {
      expansion.dropMissing(
        (overview()?.phases ?? []).map((view) => view.phase.id),
      );
      await expansion.refreshExpanded();
    },
  });

  cleanup(() => {
    alive = false;
    loader.dispose();
  });

  async function toggleCollapse(id: PlanNodeId): Promise<void> {
    if (childCountOf(views(), id) === 0) {
      return;
    }
    const current = collapsed();
    collapsed.set(
      current.includes(id)
        ? current.filter((item) => item !== id)
        : [...current, id],
    );
    await loader.reload({ keepView: true });
  }

  function select(id: PlanNodeId | null, openPanel: boolean): void {
    selectedId.set(id);
    focusedId.set(id);
    if (id == null) {
      panelOpen.set(false);
      detail.set(null);
      return;
    }
    if (openPanel) {
      panelOpen.set(true);
      revealSelected();
      void loader.loadDetail(id);
    }
  }

  function revealSelected(): void {
    const id = selectedId();
    const node = nodes().find((item) => item.id === id);
    const size = viewSize();
    if (node == null) {
      return;
    }
    viewport.set(
      revealNode(
        viewport(),
        { x: node.x, y: node.y, w: node.w + 12, h: node.h },
        size.width,
        size.height,
        32,
      ),
    );
  }

  function closePanel(): void {
    panelOpen.set(false);
  }

  function setViewSize(width: number, height: number): void {
    if (width < 8 || height < 8) {
      return;
    }
    viewSize.set({ width, height });
    if (nodes().length === 0) {
      return;
    }
    if (!focusedOnce) {
      focusRoot();
      return;
    }
    if (!userMoved) {
      placeRoot();
    }
    if (panelOpen()) {
      revealSelected();
    }
  }

  function placeRoot(): void {
    const size = viewSize();
    const next = rootViewport(nodes(), size.width, size.height);
    if (next != null) {
      viewport.set(next);
    }
  }

  function focusRoot(): void {
    if (rootViewport(nodes(), viewSize().width, viewSize().height) == null) {
      return;
    }
    placeRoot();
    focusedOnce = true;
    userMoved = false;
    if (focusedId() == null) {
      const root = nodes().find((node) => node.parent == null) ?? nodes()[0];
      if (root != null) {
        focusedId.set(root.id);
      }
    }
  }

  function fit(): void {
    const size = viewSize();
    userMoved = true;
    viewport.set(fittedViewport(nodes(), size.width, size.height));
  }

  function zoomBy(factor: number): void {
    const size = viewSize();
    userMoved = true;
    viewport.update((vp) => zoomedViewport(vp, factor, size.width, size.height));
  }

  async function setPhase(id: string | null): Promise<void> {
    phaseId.set(id);
    if (id == null) {
      dimmedIds.set(new Set());
      return;
    }
    await refreshPhaseDim();
  }

  function empty(): boolean {
    return overview() != null && overview()!.nodes.length === 0;
  }

  return {
    overview,
    nodes,
    edges,
    collapsed,
    viewport,
    selectedId,
    focusedId,
    detail,
    panelOpen,
    phaseId,
    dimmedIds,
    loading,
    loadError,
    nowMs,
    nowTick,
    reload: loader.reload,
    toggleCollapse,
    select,
    closePanel,
    setViewSize,
    focusRoot,
    fit,
    zoomBy,
    setPhase,
    setViewport: (next: Viewport) => {
      userMoved = true;
      viewport.set(next);
    },
    setFocused: (id: PlanNodeId | null) => focusedId.set(id),
    childCount: (id: string) => childCountOf(views(), id),
    hiddenCount: (id: string) =>
      collapsed().includes(id) ? childCountOf(views(), id) : 0,
    collapsedSet: () => new Set(collapsed()),
    newIds: () => {
      nowTick();
      return activeNewIds(live(), nowMs());
    },
    liveVisible: () => {
      nowTick();
      return liveBannerVisible(live(), nowMs());
    },
    liveText: () => liveBannerText(nodes().length, live().newestTitle),
    empty,
    phases: () => orderedPlanPhases(overview()?.phases ?? []),
    phaseExpanded: expansion.isExpanded,
    phaseDetail: expansion.detailOf,
    phaseLoading: expansion.loadingOf,
    phaseError: expansion.errorOf,
    togglePhase: expansion.toggle,
  };
}
