import { expect, test } from "nsh/test";
import type { PlanMapNode } from "../../api";
import { bendBoxes, dependsRoute } from "./plan-edges";

function box(
  id: string,
  x: number,
  y: number,
): PlanMapNode {
  return {
    id,
    parent: null,
    title: id,
    kind: "module",
    status: "todo",
    percent: 0,
    role: "backend",
    x,
    y,
    w: 220,
    h: 64,
  };
}

const link = (from: string, to: string) => ({ from, to, kind: "depends_on" as const });

test("cards of one column are linked past their right edges, clear of the toggle", () => {
  const above = box("api", 490, 0);
  const below = box("pay", 490, 90);
  const { start, c1, c2, end } = dependsRoute(below, above);
  expect([start.x, end.x]).toEqual([710, 710]);
  expect([start.y, end.y]).toEqual([below.y + 16, above.y + 48]);
  expect(c1.x > 710 && c2.x === c1.x).toBe(true);
});

test("an arrow further down its column bends further out, up to a limit", () => {
  const top = box("a", 0, 0);
  const reach = (y: number): number => dependsRoute(box("b", 0, y), top).c1.x - 220;
  expect(reach(90) < reach(450)).toBe(true);
  expect(reach(5000)).toBe(reach(9000));
});

test("cards of different columns keep their facing edges", () => {
  const from = box("a", 0, 40);
  const to = box("b", 300, 40);
  const { start, end } = dependsRoute(from, to);
  expect([start.x, end.x]).toEqual([220, 300]);
  expect([start.y, end.y]).toEqual([72, 72]);
});

test("fitting counts the bends of one column only", () => {
  const nodes = [box("a", 0, 0), box("b", 0, 900), box("c", 300, 0)];
  const [bend, ...rest] = bendBoxes(nodes, [link("b", "a"), link("c", "a")]);
  expect(rest.length).toBe(0);
  expect(bend!.x).toBe(220);
  expect(bend!.x + bend!.w > 220 + 100).toBe(true);
});
