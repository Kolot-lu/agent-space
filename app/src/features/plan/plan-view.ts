import {
  fitViewport,
  placeNodeLeft,
  zoomAt,
  type MapBox,
  type Viewport,
} from "./viewport";
import type { PlanMapNode } from "../../api";

export function rootViewport(
  nodes: readonly PlanMapNode[],
  width: number,
  height: number,
): Viewport | null {
  const root = nodes.find((node) => node.parent == null) ?? nodes[0] ?? null;
  if (root == null || width < 8 || height < 8) {
    return null;
  }
  return placeNodeLeft(root, height, 1, 32);
}

export function fittedViewport(
  nodes: readonly MapBox[],
  width: number,
  height: number,
): Viewport {
  return fitViewport(nodes, width, height);
}

/** Pans so `node` stays inside the view, keeping the current zoom. */
export function revealNode(
  vp: Viewport,
  node: { readonly x: number; readonly y: number; readonly w: number; readonly h: number },
  viewW: number,
  viewH: number,
  padding = 24,
): Viewport {
  const left = node.x * vp.zoom + vp.x;
  const top = node.y * vp.zoom + vp.y;
  const right = (node.x + node.w) * vp.zoom + vp.x;
  const bottom = (node.y + node.h) * vp.zoom + vp.y;
  let x = vp.x;
  let y = vp.y;
  if (left < padding) {
    x += padding - left;
  } else if (right > viewW - padding) {
    x -= right - (viewW - padding);
  }
  if (top < padding) {
    y += padding - top;
  } else if (bottom > viewH - padding) {
    y -= bottom - (viewH - padding);
  }
  return { x, y, zoom: vp.zoom };
}

export function zoomedViewport(
  vp: Viewport,
  factor: number,
  width: number,
  height: number,
): Viewport {
  return zoomAt(vp, vp.zoom * factor, width / 2, height / 2);
}
