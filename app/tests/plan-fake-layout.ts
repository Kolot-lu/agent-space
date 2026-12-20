import type { NodeBox, PlanNode, PlanNodeId } from "../src/generated";

const NODE_W = 220;
const NODE_H = 64;
const GAP_X = 80;
const GAP_Y = 16;

/** Test stand-in for daemon layout. The UI never runs this. */
export function layoutPlanBoxes(
  nodes: readonly PlanNode[],
  collapsed: readonly PlanNodeId[],
): NodeBox[] {
  if (nodes.length === 0) {
    return [];
  }
  const collapsedSet = new Set(collapsed);
  const byId = new Map(nodes.map((node) => [node.id, node]));
  const children = new Map<string, PlanNode[]>();
  for (const node of nodes) {
    if (node.parent == null || !byId.has(node.parent)) {
      continue;
    }
    const list = children.get(node.parent) ?? [];
    list.push(node);
    children.set(node.parent, list);
  }
  for (const list of children.values()) {
    list.sort((left, right) => left.order - right.order || left.id.localeCompare(right.id));
  }
  const roots = nodes
    .filter((node) => node.parent == null || !byId.has(node.parent))
    .slice()
    .sort((left, right) => left.order - right.order);
  const boxes: NodeBox[] = [];
  let nextY = 0;
  const place = (id: string, depth: number): number => {
    const visible = collapsedSet.has(id) ? [] : (children.get(id) ?? []);
    let yCenter: number;
    if (visible.length === 0) {
      const top = nextY;
      nextY += NODE_H + GAP_Y;
      yCenter = top + NODE_H / 2;
    } else {
      const centers = visible.map((child) => place(child.id, depth + 1));
      yCenter = ((centers[0] ?? 0) + (centers[centers.length - 1] ?? 0)) / 2;
    }
    boxes.push({
      id,
      x: depth * (NODE_W + GAP_X),
      y: yCenter - NODE_H / 2,
      w: NODE_W,
      h: NODE_H,
    });
    return yCenter;
  };
  for (const root of roots) {
    place(root.id, 0);
  }
  return boxes;
}
