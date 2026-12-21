import { Text, View, cleanup, effect, keymap, signal, untracked } from "nsh";
import type { DaemonClient } from "../../api";
import type { Project } from "../../generated";
import { Banner, EmptyState, LoadingIndicator } from "../../ui";
import { MindMapCanvas } from "./mind-map-canvas";
import { NodePanel } from "./node-panel";
import {
  createPlanController,
  type PlanController,
} from "./plan-controller";
import { moveTreeCursor } from "./plan-tree";
import { PlanPhases } from "./plan-phases";
import { PlanLegend, PlanToolbar, type PlanTab } from "./plan-toolbar";

export type PlanScreenProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  readonly controller?: PlanController;
};

/**
 * Project Plan: mind map canvas, node panel and the Phases tab.
 */
export function PlanScreen(props: PlanScreenProps) {
  const controller =
    props.controller ??
    createPlanController({
      getClient: () => props.client,
      getProjectId: () => props.project.id,
    });
  const tab = signal<PlanTab>("map");

  effect(() => {
    untracked(() => {
      void controller.reload();
    });
  });

  const onCanvasKey = (key: string): void => {
    if (tab() !== "map") {
      return;
    }
    if (key === "Escape") {
      controller.select(null, false);
      return;
    }
    if (key === "Enter") {
      const id = controller.focusedId() ?? controller.nodes()[0]?.id ?? null;
      if (id != null) {
        controller.select(id, true);
      }
      return;
    }
    if (key === " " || key === "Space" || key === "Spacebar" || key === "space") {
      const id = controller.focusedId();
      if (id != null) {
        void controller.toggleCollapse(id);
      }
      return;
    }
    const move =
      key === "ArrowLeft"
        ? "parent"
        : key === "ArrowRight"
          ? "child"
          : key === "ArrowUp"
            ? "prev"
            : key === "ArrowDown"
              ? "next"
              : null;
    if (move == null) {
      return;
    }
    const next = moveTreeCursor(
      controller.nodes(),
      controller.focusedId(),
      move,
    );
    controller.setFocused(next);
  };

  const unbindKeys = keymap.bind({
    left: () => onCanvasKey("ArrowLeft"),
    right: () => onCanvasKey("ArrowRight"),
    up: () => onCanvasKey("ArrowUp"),
    down: () => onCanvasKey("ArrowDown"),
    enter: () => onCanvasKey("Enter"),
    space: () => onCanvasKey(" "),
    escape: () => onCanvasKey("Escape"),
  });
  cleanup(unbindKeys);

  return (
    <View
      testID="plan-screen"
      class="flex-1 min-w-0 min-h-0 flex-col bg-background"
    >
      <PlanToolbar
        tab={tab()}
        onTab={(next) => tab.set(next)}
        phases={controller.phases()}
        phaseId={controller.phaseId()}
        onPhase={(id) => {
          void controller.setPhase(id);
        }}
        zoom={controller.viewport().zoom}
        onZoomOut={() => controller.zoomBy(1 / 1.15)}
        onZoomIn={() => controller.zoomBy(1.15)}
        onFit={() => controller.fit()}
        onRoot={() => {
          controller.focusRoot();
          const root =
            controller.nodes().find((node) => node.parent == null) ??
            controller.nodes()[0];
          if (root != null) {
            controller.setFocused(root.id);
          }
        }}
        showMapControls={!controller.empty()}
      />
      <If when={controller.loading() && controller.overview() == null}>
        <View class="px-5 py-8">
          <LoadingIndicator label="Loading plan" testID="plan-loading" />
        </View>
      </If>
      <If when={controller.loadError() != null && controller.overview() == null}>
        <Text testID="plan-load-error" class="px-5 py-4 text-[13px] text-destructive">
          {controller.loadError() ?? ""}
        </Text>
      </If>
      <If when={controller.empty()}>
        <EmptyState
          testID="plan-empty"
          title="No plan yet"
          description="Ask the coordinator to plan this project."
        />
      </If>
      <If
        when={
          tab() === "phases" &&
          controller.overview() != null &&
          !controller.empty()
        }
      >
        <PlanPhases controller={controller} />
      </If>
      <If
        when={
          tab() === "map" &&
          controller.overview() != null &&
          !controller.empty()
        }
      >
        <View class="flex-1 min-h-0 flex-row">
          <View class="flex-1 min-w-0 min-h-0 flex-col bg-canvas">
            <If when={controller.liveVisible()}>
              <Banner tone="info" icon="spark" testID="plan-live-banner">
                <Text class="text-[13px] text-foreground">
                  {controller.liveText()}
                </Text>
              </Banner>
            </If>
            <PlanLegend />
            <View
              testID="plan-visible-nodes"
              class="absolute w-px h-px overflow-hidden"
              accessibilityLabel="Visible plan nodes"
            >
              <Each of={controller.nodes()}>
                {(node) => (
                  <Text
                    testID={`plan-node-${node().id}`}
                    accessibilityLabel={node().title}
                  >
                    {node().title}
                  </Text>
                )}
              </Each>
            </View>
            <View class="flex-1 min-h-0 relative">
              <MindMapCanvas
                nodes={() => controller.nodes()}
                edges={() => controller.edges()}
                viewport={() => controller.viewport()}
                selectedId={() => controller.selectedId()}
                focusedId={() => controller.focusedId()}
                newIds={() => controller.newIds()}
                dimmedIds={() => controller.dimmedIds()}
                collapsedIds={() => controller.collapsedSet()}
                childCount={(id) => controller.childCount(id)}
                hiddenCount={(id) => controller.hiddenCount(id)}
                onViewport={(next) => controller.setViewport(next)}
                onSelect={(id) => controller.select(id, id != null)}
                onToggleCollapse={(id) => {
                  void controller.toggleCollapse(id);
                }}
                onViewSize={(w, h) => controller.setViewSize(w, h)}
                onKey={onCanvasKey}
              />
            </View>
          </View>
          <If when={controller.panelOpen() && controller.detail() != null}>
            <NodePanel
              detail={controller.detail()}
              nowMs={controller.nowMs()}
              onClose={() => controller.closePanel()}
              repos={props.project.repos}
            />
          </If>
        </View>
      </If>
    </View>
  );
}
