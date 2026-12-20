import type { PlanMapNode } from "../../api";

export function hitNode(
  nodes: readonly PlanMapNode[],
  worldX: number,
  worldY: number,
): PlanMapNode | null {
  for (let i = nodes.length - 1; i >= 0; i -= 1) {
    const node = nodes[i];
    if (node == null) {
      continue;
    }
    if (
      worldX >= node.x &&
      worldX <= node.x + node.w &&
      worldY >= node.y &&
      worldY <= node.y + node.h
    ) {
      return node;
    }
  }
  return null;
}

export const TOGGLE_SIZE = 16;

/** Small toggle on the right edge of a parent card. */
export function collapseChipBox(
  node: PlanMapNode,
  collapsed: boolean,
  hiddenCount: number,
): {
  x: number;
  y: number;
  w: number;
  h: number;
} {
  const label = `+${hiddenCount}`;
  const w = collapsed ? Math.max(TOGGLE_SIZE, 8 + label.length * 7) : TOGGLE_SIZE;
  return {
    x: node.x + node.w - TOGGLE_SIZE / 2,
    y: node.y + (node.h - TOGGLE_SIZE) / 2,
    w,
    h: TOGGLE_SIZE,
  };
}

export function hitCollapseChip(
  nodes: readonly PlanMapNode[],
  childCount: (id: string) => number,
  hiddenCount: (id: string) => number,
  collapsedIds: ReadonlySet<string>,
  worldX: number,
  worldY: number,
): PlanMapNode | null {
  for (let i = nodes.length - 1; i >= 0; i -= 1) {
    const node = nodes[i];
    if (node == null || childCount(node.id) === 0) {
      continue;
    }
    const chip = collapseChipBox(
      node,
      collapsedIds.has(node.id),
      hiddenCount(node.id),
    );
    if (
      worldX >= chip.x &&
      worldX <= chip.x + chip.w &&
      worldY >= chip.y &&
      worldY <= chip.y + chip.h
    ) {
      return node;
    }
  }
  return null;
}
