import { expect, test } from "nsh/test";
import { revealNode } from "./plan-view";
import {
  fitViewport,
  placeNodeLeft,
  screenToWorld,
  worldToScreen,
  zoomAt,
} from "./viewport";

test("zoomAt keeps the cursor point", () => {
  const vp = { x: 40, y: 20, zoom: 1 };
  const next = zoomAt(vp, 1.5, 100, 80);
  const before = screenToWorld(vp, 100, 80);
  const after = screenToWorld(next, 100, 80);
  expect(Math.abs(after.x - before.x) < 1e-9).toBe(true);
  expect(Math.abs(after.y - before.y) < 1e-9).toBe(true);
});

test("screenToWorld round-trips through worldToScreen", () => {
  const vp = { x: 12, y: -8, zoom: 1.25 };
  const world = screenToWorld(vp, 200, 90);
  const screen = worldToScreen(vp, world.x, world.y);
  expect(Math.abs(screen.x - 200) < 1e-9).toBe(true);
  expect(Math.abs(screen.y - 90) < 1e-9).toBe(true);
});

test("Fit covers the visible boxes", () => {
  const boxes = [
    { x: 0, y: 0, w: 220, h: 64 },
    { x: 300, y: 80, w: 220, h: 64 },
  ];
  const vp = fitViewport(boxes, 800, 600, 32);
  expect(vp.zoom).toBeGreaterThan(0);
  const left = boxes[0]!.x * vp.zoom + vp.x;
  const right = (boxes[1]!.x + boxes[1]!.w) * vp.zoom + vp.x;
  expect(left).toBeGreaterThanOrEqual(0);
  expect(right).toBeLessThanOrEqual(800);
});

test("placeNodeLeft puts the root at the left padding", () => {
  const root = { x: 0, y: 200, w: 220, h: 64 };
  const vp = placeNodeLeft(root, 600, 1, 32);
  expect(root.x * vp.zoom + vp.x).toBe(32);
  expect((root.y + root.h / 2) * vp.zoom + vp.y).toBe(300);
});

test("revealNode pans a clipped card back into the view", () => {
  const vp = { x: 40, y: 40, zoom: 1 };
  const node = { x: 700, y: 80, w: 220, h: 64 };
  const next = revealNode(vp, node, 800, 600, 24);
  const right = (node.x + node.w) * next.zoom + next.x;
  expect(right).toBeLessThanOrEqual(800 - 24);
  expect(next.zoom).toBe(1);
});
