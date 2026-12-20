import type { CanvasRenderingContext2D } from "nsh";
import type { PlanEdge } from "../../generated";
import type { PlanMapNode } from "../../api";
import { collapseChipBox } from "./hit-test";

function byId(nodes: readonly PlanMapNode[]): Map<string, PlanMapNode> {
  return new Map(nodes.map((node) => [node.id, node]));
}

type EdgePort = {
  readonly x: number;
  readonly y: number;
  readonly dx: number;
  readonly dy: number;
};

/** Parent links as horizontal cubic curves, leaving after the collapse toggle. */
export function drawParentEdges(
  cx: CanvasRenderingContext2D,
  nodes: readonly PlanMapNode[],
  stroke: string,
): void {
  const map = byId(nodes);
  cx.strokeStyle = stroke;
  cx.lineWidth = 1.5;
  cx.lineCap = "round";
  cx.setLineDash([]);
  for (const node of nodes) {
    if (node.parent == null) {
      continue;
    }
    const parent = map.get(node.parent);
    if (parent == null) {
      continue;
    }
    const chip = collapseChipBox(parent, false, 0);
    const x1 = chip.x + chip.w;
    const y1 = parent.y + parent.h / 2;
    const x2 = node.x;
    const y2 = node.y + node.h / 2;
    const mx = (x1 + x2) / 2;
    cx.beginPath();
    cx.moveTo(x1, y1);
    cx.bezierCurveTo(mx, y1, mx, y2, x2, y2);
    cx.stroke();
  }
}

/** Dashed depends-on arrows between the facing edges of visible nodes. */
export function drawDependsEdges(
  cx: CanvasRenderingContext2D,
  nodes: readonly PlanMapNode[],
  edges: readonly PlanEdge[],
  stroke: string,
): void {
  const map = byId(nodes);
  cx.strokeStyle = stroke;
  cx.fillStyle = stroke;
  cx.lineWidth = 1.5;
  cx.setLineDash([4, 3]);
  for (const edge of edges) {
    if (edge.kind !== "depends_on") {
      continue;
    }
    const from = map.get(edge.from);
    const to = map.get(edge.to);
    if (from == null || to == null) {
      continue;
    }
    const start = sourcePort(from, to);
    const end = targetPort(from, to);
    const handle = Math.max(24, Math.hypot(end.x - start.x, end.y - start.y) / 3);
    cx.beginPath();
    cx.moveTo(start.x, start.y);
    cx.bezierCurveTo(
      start.x + start.dx * handle,
      start.y + start.dy * handle,
      end.x + end.dx * handle,
      end.y + end.dy * handle,
      end.x,
      end.y,
    );
    cx.stroke();
    cx.setLineDash([]);
    drawArrow(cx, end.x, end.y, end.x + end.dx * 8, end.y + end.dy * 8);
    cx.setLineDash([4, 3]);
  }
  cx.setLineDash([]);
}

export function sourcePort(from: PlanMapNode, to: PlanMapNode): EdgePort {
  return facingPort(from, to);
}

export function targetPort(from: PlanMapNode, to: PlanMapNode): EdgePort {
  return facingPort(to, from);
}

function facingPort(node: PlanMapNode, other: PlanMapNode): EdgePort {
  const cx = node.x + node.w / 2;
  const cy = node.y + node.h / 2;
  const ox = other.x + other.w / 2;
  const oy = other.y + other.h / 2;
  const dx = ox - cx;
  const dy = oy - cy;
  if (Math.abs(dx) >= Math.abs(dy)) {
    const right = dx >= 0;
    return {
      x: right ? node.x + node.w : node.x,
      y: cy,
      dx: right ? 1 : -1,
      dy: 0,
    };
  }
  const below = dy >= 0;
  return {
    x: cx,
    y: below ? node.y + node.h : node.y,
    dx: 0,
    dy: below ? 1 : -1,
  };
}

function drawArrow(
  cx: CanvasRenderingContext2D,
  tipX: number,
  tipY: number,
  fromX: number,
  fromY: number,
): void {
  const angle = Math.atan2(tipY - fromY, tipX - fromX);
  const size = 7;
  cx.beginPath();
  cx.moveTo(tipX, tipY);
  cx.lineTo(
    tipX - size * Math.cos(angle - Math.PI / 6),
    tipY - size * Math.sin(angle - Math.PI / 6),
  );
  cx.lineTo(
    tipX - size * Math.cos(angle + Math.PI / 6),
    tipY - size * Math.sin(angle + Math.PI / 6),
  );
  cx.closePath();
  cx.fill();
}
