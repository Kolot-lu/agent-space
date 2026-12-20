import { expect, test } from "nsh/test";
import type { PlanMapNode } from "../../api";
import { collapseChipBox, hitCollapseChip, hitNode } from "./hit-test";
import { panBy, screenToWorld, zoomAt } from "./viewport";

const NODES: PlanMapNode[] = [
  {
    id: "a",
    parent: null,
    title: "Shop API",
    kind: "product",
    status: "in_progress",
    percent: 62,
    role: "coordinator",
    x: 0,
    y: 40,
    w: 220,
    h: 64,
  },
  {
    id: "b",
    parent: "a",
    title: "Orders API",
    kind: "module",
    status: "in_progress",
    percent: 80,
    role: "backend",
    x: 300,
    y: 40,
    w: 220,
    h: 64,
  },
];

test("hit-testing selects the right node after pan and zoom", () => {
  let vp = { x: 10, y: 10, zoom: 1 };
  vp = panBy(vp, 30, -12);
  vp = zoomAt(vp, 1.5, 200, 120);
  const screenX = 410 * vp.zoom + vp.x;
  const screenY = 72 * vp.zoom + vp.y;
  const world = screenToWorld(vp, screenX, screenY);
  const hit = hitNode(NODES, world.x, world.y);
  expect(hit?.id).toBe("b");
});

test("collapse toggle hit-testing uses the small control on the card edge", () => {
  const chip = collapseChipBox(NODES[0]!, false, 0);
  expect(chip.w).toBe(16);
  expect(chip.h).toBe(16);
  const hit = hitCollapseChip(
    NODES,
    () => 1,
    () => 0,
    new Set(),
    chip.x + chip.w / 2,
    chip.y + chip.h / 2,
  );
  expect(hit?.id).toBe("a");
});
