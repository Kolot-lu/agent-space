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

/** A depends-on arrow as one cubic curve: `start` on the dependent card, `end` on the other. */
export type DependsRoute = {
  readonly start: EdgePort;
  readonly c1: { readonly x: number; readonly y: number };
  readonly c2: { readonly x: number; readonly y: number };
  readonly end: EdgePort;
};

/** How far the handles of an arrow within one column reach past it; longer arrows bend wider. */
const BEND_MIN = 36;
const BEND_PER_PX = 0.2;
const BEND_MAX = 220;

function sameColumn(a: PlanMapNode, b: PlanMapNode): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w;
}

/**
 * Cards of one column are linked past their right edges, leaving above and arriving below
 * the middle where the collapse toggle sits. Others are linked between their facing edges.
 */
export function dependsRoute(from: PlanMapNode, to: PlanMapNode): DependsRoute {
  if (sameColumn(from, to)) {
    const start = { x: from.x + from.w, y: from.y + from.h / 4, dx: 1, dy: 0 };
    const end = { x: to.x + to.w, y: to.y + (to.h * 3) / 4, dx: 1, dy: 0 };
    const reach = Math.min(BEND_MAX, BEND_MIN + Math.abs(end.y - start.y) * BEND_PER_PX);
    const outer = Math.max(start.x, end.x) + reach;
    return { start, c1: { x: outer, y: start.y }, c2: { x: outer, y: end.y }, end };
  }
  const start = facingPort(from, to);
  const end = facingPort(to, from);
  const handle = Math.max(24, Math.hypot(end.x - start.x, end.y - start.y) / 3);
  return {
    start,
    c1: { x: start.x + start.dx * handle, y: start.y + start.dy * handle },
    c2: { x: end.x + end.dx * handle, y: end.y + end.dy * handle },
    end,
  };
}

function dependsPairs(
  nodes: readonly PlanMapNode[],
  edges: readonly PlanEdge[],
): { readonly from: PlanMapNode; readonly to: PlanMapNode }[] {
  const map = byId(nodes);
  return edges.flatMap((edge) => {
    const from = map.get(edge.from);
    const to = map.get(edge.to);
    return edge.kind === "depends_on" && from != null && to != null ? [{ from, to }] : [];
  });
}

/** Room the bends take beside their columns, so that fitting the map shows them. */
export function bendBoxes(
  nodes: readonly PlanMapNode[],
  edges: readonly PlanEdge[],
): { x: number; y: number; w: number; h: number }[] {
  return dependsPairs(nodes, edges)
    .filter(({ from, to }) => sameColumn(from, to))
    .map(({ from, to }) => {
      const route = dependsRoute(from, to);
      const left = Math.max(route.start.x, route.end.x);
      // A cubic with both handles at one x reaches three quarters of the way there.
      return {
        x: left,
        y: Math.min(route.start.y, route.end.y),
        w: (route.c1.x - left) * 0.75,
        h: Math.abs(route.end.y - route.start.y),
      };
    });
}

export type DependsColors = {
  readonly quiet: string;
  readonly selected: string;
};

/**
 * Dashed depends-on arrows, drawn before the cards so that no line covers their text. They
 * are quiet; with a card selected its own stand out in the accent colour.
 */
export function drawDependsEdges(
  cx: CanvasRenderingContext2D,
  nodes: readonly PlanMapNode[],
  edges: readonly PlanEdge[],
  colors: DependsColors,
  selectedId: string | null,
): void {
  const pairs = dependsPairs(nodes, edges);
  const own = (pair: (typeof pairs)[number]): boolean =>
    pair.from.id === selectedId || pair.to.id === selectedId;
  cx.save();
  cx.lineWidth = 1.5;
  // The selected card's arrows last, on top of the others.
  for (const pair of [...pairs.filter((p) => !own(p)), ...pairs.filter(own)]) {
    const { start, c1, c2, end } = dependsRoute(pair.from, pair.to);
    const color = own(pair) ? colors.selected : colors.quiet;
    cx.globalAlpha = own(pair) ? 1 : selectedId == null ? 0.55 : 0.2;
    cx.strokeStyle = color;
    cx.fillStyle = color;
    cx.setLineDash([4, 3]);
    cx.beginPath();
    cx.moveTo(start.x, start.y);
    cx.bezierCurveTo(c1.x, c1.y, c2.x, c2.y, end.x, end.y);
    cx.stroke();
    cx.setLineDash([]);
    drawArrow(cx, end.x, end.y, end.x + end.dx * 8, end.y + end.dy * 8);
  }
  cx.restore();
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
