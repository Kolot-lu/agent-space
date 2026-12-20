import { expect, test } from "nsh/test";
import type { PlanMapNode } from "../../api";
import { sourcePort, targetPort } from "./plan-edges";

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

test("dependency ports use the facing edges", () => {
  const payments = box("pay", 490, 280);
  const ordersApi = box("api", 490, 190);
  const start = sourcePort(payments, ordersApi);
  const end = targetPort(payments, ordersApi);
  expect(start.y).toBe(payments.y);
  expect(end.y).toBe(ordersApi.y + ordersApi.h);
  expect(end.x).toBe(ordersApi.x + ordersApi.w / 2);
});

test("a node to the right is entered on its left edge", () => {
  const from = box("a", 0, 40);
  const to = box("b", 300, 40);
  const end = targetPort(from, to);
  expect(end.x).toBe(to.x);
  expect(end.y).toBe(to.y + to.h / 2);
});
