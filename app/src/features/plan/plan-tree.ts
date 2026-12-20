import type { PlanMapNode } from "../../api";
import type { NodeView, PlanNodeId } from "../../generated";

export function childrenOf(
  views: readonly NodeView[],
  parent: PlanNodeId,
): NodeView[] {
  return views
    .filter((view) => view.node.parent === parent)
    .slice()
    .sort((left, right) => left.node.order - right.node.order);
}

export function childCountOf(
  views: readonly NodeView[],
  id: PlanNodeId,
): number {
  return views.filter((view) => view.node.parent === id).length;
}

export type TreeMove = "parent" | "child" | "prev" | "next";

/**
 * Keyboard cursor along the visible tree.
 * Left = parent, right = first visible child, up/down = siblings.
 */
export function moveTreeCursor(
  nodes: readonly PlanMapNode[],
  currentId: PlanNodeId | null,
  move: TreeMove,
): PlanNodeId | null {
  if (nodes.length === 0) {
    return null;
  }
  const root = nodes.find((node) => node.parent == null) ?? nodes[0];
  if (root == null) {
    return null;
  }
  if (currentId == null) {
    return root.id;
  }
  const current = nodes.find((node) => node.id === currentId);
  if (current == null) {
    return root.id;
  }
  if (move === "parent") {
    return current.parent ?? current.id;
  }
  if (move === "child") {
    const child = nodes.find((node) => node.parent === current.id);
    return child?.id ?? current.id;
  }
  const siblings = nodes.filter((node) => node.parent === current.parent);
  const index = siblings.findIndex((node) => node.id === current.id);
  if (index < 0) {
    return current.id;
  }
  if (move === "prev") {
    return siblings[Math.max(0, index - 1)]?.id ?? current.id;
  }
  return siblings[Math.min(siblings.length - 1, index + 1)]?.id ?? current.id;
}

export function descendantIds(
  views: readonly NodeView[],
  id: PlanNodeId,
): Set<PlanNodeId> {
  const ids = new Set<PlanNodeId>([id]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const view of views) {
      const parent = view.node.parent;
      if (parent != null && ids.has(parent) && !ids.has(view.node.id)) {
        ids.add(view.node.id);
        grew = true;
      }
    }
  }
  return ids;
}
