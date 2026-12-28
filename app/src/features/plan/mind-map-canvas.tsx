import {
  Canvas,
  PanResponder,
  token,
  type PinchEvent,
  type WheelEvent,
} from "nsh";
import type { PlanEdge } from "../../generated";
import type { PlanMapNode } from "../../api";
import { hitCollapseChip, hitNode } from "./hit-test";
import { drawNodeCard } from "./node-card";
import { drawDependsEdges, drawParentEdges } from "./plan-edges";
import { focusedNodeLabel } from "./plan-status";
import {
  panBy,
  screenToWorld,
  zoomAt,
  type Viewport,
} from "./viewport";

export type MindMapCanvasProps = {
  readonly nodes: () => readonly PlanMapNode[];
  readonly edges: () => readonly PlanEdge[];
  readonly viewport: () => Viewport;
  readonly selectedId: () => string | null;
  readonly focusedId: () => string | null;
  readonly newIds: () => ReadonlySet<string>;
  readonly dimmedIds: () => ReadonlySet<string>;
  readonly collapsedIds: () => ReadonlySet<string>;
  readonly childCount: (id: string) => number;
  readonly hiddenCount: (id: string) => number;
  readonly onViewport: (next: Viewport) => void;
  readonly onSelect: (id: string | null) => void;
  readonly onToggleCollapse: (id: string) => void;
  readonly onViewSize: (width: number, height: number) => void;
  readonly onKey: (key: string) => void;
};

/**
 * One viewport-sized canvas: edges, cards, pan, zoom and hit-testing.
 */
export function MindMapCanvas(props: MindMapCanvasProps) {
  let panStart: Viewport = props.viewport();
  let dragged = false;

  const pan = PanResponder.create({
    onMoveShouldSetPanResponder: (_event, gesture) =>
      Math.abs(gesture.dx) > 4 || Math.abs(gesture.dy) > 4,
    onPanResponderGrant: () => {
      panStart = props.viewport();
      dragged = true;
    },
    onPanResponderMove: (_event, gesture) => {
      props.onViewport(panBy(panStart, gesture.dx, gesture.dy));
    },
    onPanResponderRelease: () => {
      dragged = false;
    },
    onPanResponderTerminate: () => {
      dragged = false;
    },
  });

  const onWheel = (event: WheelEvent): void => {
    const unit = event.deltaMode === "lines" ? 16 : 1;
    const zooming = event.modifiers.platform || event.modifiers.control;
    if (zooming) {
      const factor = Math.exp((-event.delta.y * unit) / 240);
      props.onViewport(
        zoomAt(
          props.viewport(),
          props.viewport().zoom * factor,
          event.position.x,
          event.position.y,
        ),
      );
      return;
    }
    props.onViewport(
      panBy(props.viewport(), -event.delta.x * unit, -event.delta.y * unit),
    );
  };

  const onPinch = (event: PinchEvent): void => {
    if (event.phase === "end") {
      return;
    }
    props.onViewport(
      zoomAt(
        props.viewport(),
        props.viewport().zoom * (1 + event.delta),
        event.position.x,
        event.position.y,
      ),
    );
  };

  const onPressAt = (x: number, y: number): void => {
    if (dragged) {
      return;
    }
    const world = screenToWorld(props.viewport(), x, y);
    const chip = hitCollapseChip(
      props.nodes(),
      props.childCount,
      props.hiddenCount,
      props.collapsedIds(),
      world.x,
      world.y,
    );
    if (chip != null) {
      props.onToggleCollapse(chip.id);
      return;
    }
    const hit = hitNode(props.nodes(), world.x, world.y);
    props.onSelect(hit?.id ?? null);
  };

  const focused = (): PlanMapNode | undefined => {
    const id = props.focusedId() ?? props.selectedId();
    return props.nodes().find((node) => node.id === id);
  };

  return (
    <Canvas
      testID="plan-canvas"
      class="absolute inset-0"
      focusable
      captureKeys={[
        "ArrowLeft",
        "ArrowRight",
        "ArrowUp",
        "ArrowDown",
        "Enter",
        "Space",
        "space",
        "Escape",
      ]}
      accessibilityLabel={
        focused() != null ? focusedNodeLabel(focused()!) : "Mind map"
      }
      onLayout={(event) =>
        props.onViewSize(event.bounds.size.width, event.bounds.size.height)
      }
      onPress={(event) => {
        if (event.clickCount === 0) {
          return;
        }
        onPressAt(event.position.x, event.position.y);
      }}
      onWheel={onWheel}
      onPinch={onPinch}
      onKeyDown={(event) => props.onKey(event.key)}
      {...pan.panHandlers}
      draw={(cx, size) => {
        const vp = props.viewport();
        const nodes = props.nodes();
        cx.fillStyle = token("canvas");
        cx.fillRect(0, 0, size.width, size.height);
        cx.save();
        cx.translate(vp.x, vp.y);
        cx.scale(vp.zoom, vp.zoom);
        drawParentEdges(cx, nodes, token("line-2"));
        const selectedId = props.selectedId();
        drawDependsEdges(
          cx,
          nodes,
          props.edges(),
          { quiet: token("fg-3"), selected: token("accent") },
          selectedId,
        );
        const focusedId = props.focusedId();
        const newIds = props.newIds();
        const dimmedIds = props.dimmedIds();
        const collapsedIds = props.collapsedIds();
        for (const node of nodes) {
          drawNodeCard(cx, node, {
            selected: node.id === selectedId,
            focused: node.id === focusedId,
            isNew: newIds.has(node.id),
            dimmed: dimmedIds.has(node.id),
            collapsed: collapsedIds.has(node.id),
            hiddenCount: props.hiddenCount(node.id),
            hasChildren: props.childCount(node.id) > 0,
          });
        }
        cx.restore();
      }}
    />
  );
}
