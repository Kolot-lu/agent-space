export type Viewport = {
  readonly x: number;
  readonly y: number;
  readonly zoom: number;
};

export type MapBox = {
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
};

export const MIN_ZOOM = 0.04;
export const MAX_ZOOM = 3;

export function clampZoom(zoom: number): number {
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
}

/** Zoom keeping the world point under `(px, py)` fixed on screen. */
export function zoomAt(
  vp: Viewport,
  nextZoom: number,
  px: number,
  py: number,
): Viewport {
  const zoom = clampZoom(nextZoom);
  const worldX = (px - vp.x) / vp.zoom;
  const worldY = (py - vp.y) / vp.zoom;
  return { x: px - worldX * zoom, y: py - worldY * zoom, zoom };
}

export function panBy(vp: Viewport, dx: number, dy: number): Viewport {
  return { x: vp.x + dx, y: vp.y + dy, zoom: vp.zoom };
}

export function focusNode(
  node: MapBox,
  viewW: number,
  viewH: number,
  zoom = 1,
): Viewport {
  const next = clampZoom(zoom);
  return {
    zoom: next,
    x: viewW / 2 - (node.x + node.w / 2) * next,
    y: viewH / 2 - (node.y + node.h / 2) * next,
  };
}

/** Places `node` at the left padding, vertically centred, at `zoom`. */
export function placeNodeLeft(
  node: MapBox,
  viewH: number,
  zoom = 1,
  padding = 32,
): Viewport {
  const next = clampZoom(zoom);
  return {
    zoom: next,
    x: padding - node.x * next,
    y: viewH / 2 - (node.y + node.h / 2) * next,
  };
}

export type GraphBounds = {
  readonly minX: number;
  readonly minY: number;
  readonly width: number;
  readonly height: number;
};

export function graphBounds(boxes: readonly MapBox[]): GraphBounds {
  if (boxes.length === 0) {
    return { minX: 0, minY: 0, width: 1, height: 1 };
  }
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const box of boxes) {
    minX = Math.min(minX, box.x);
    minY = Math.min(minY, box.y);
    maxX = Math.max(maxX, box.x + box.w);
    maxY = Math.max(maxY, box.y + box.h);
  }
  return { minX, minY, width: maxX - minX, height: maxY - minY };
}

/** Fits the currently visible boxes, not the fully expanded tree. */
export function fitViewport(
  boxes: readonly MapBox[],
  viewW: number,
  viewH: number,
  padding = 32,
): Viewport {
  const bounds = graphBounds(boxes);
  const zoom = clampZoom(
    Math.min(
      (viewW - padding * 2) / Math.max(bounds.width, 1),
      (viewH - padding * 2) / Math.max(bounds.height, 1),
    ),
  );
  return {
    zoom,
    x: (viewW - bounds.width * zoom) / 2 - bounds.minX * zoom,
    y: (viewH - bounds.height * zoom) / 2 - bounds.minY * zoom,
  };
}

export function screenToWorld(
  vp: Viewport,
  sx: number,
  sy: number,
): { x: number; y: number } {
  return { x: (sx - vp.x) / vp.zoom, y: (sy - vp.y) / vp.zoom };
}

export function worldToScreen(
  vp: Viewport,
  wx: number,
  wy: number,
): { x: number; y: number } {
  return { x: wx * vp.zoom + vp.x, y: wy * vp.zoom + vp.y };
}
