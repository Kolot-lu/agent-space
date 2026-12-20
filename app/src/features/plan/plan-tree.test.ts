import { expect, test } from "nsh/test";
import type { PlanMapNode } from "../../api";
import { defaultCollapsedIds } from "../../api";
import type { NodeView } from "../../generated";
import { SAMPLE_PROJECT_ID } from "../../api/sample-project";
import { moveTreeCursor } from "./plan-tree";

const NODES: PlanMapNode[] = [
  node("root", null, "Shop API", "product"),
  node("cat", "root", "Catalog", "area"),
  node("ord", "root", "Orders", "area"),
  node("api", "ord", "Orders API", "module"),
];

test("keyboard cursor moves along the tree", () => {
  expect(moveTreeCursor(NODES, "root", "child")).toBe("cat");
  expect(moveTreeCursor(NODES, "cat", "next")).toBe("ord");
  expect(moveTreeCursor(NODES, "ord", "child")).toBe("api");
  expect(moveTreeCursor(NODES, "api", "parent")).toBe("ord");
  expect(moveTreeCursor(NODES, "ord", "prev")).toBe("cat");
});

test("default collapsed set is every feature that has children", () => {
  const views: NodeView[] = [
    view("root", undefined, "product"),
    view("feat", "root", "feature"),
    view("child", "feat", "feature"),
    view("mod", "root", "module"),
    view("leaf", "mod", "feature"),
  ];
  expect(defaultCollapsedIds(views)).toEqual(["feat"]);
});

function node(
  id: string,
  parent: string | null,
  title: string,
  kind: PlanMapNode["kind"],
): PlanMapNode {
  return {
    id,
    parent,
    title,
    kind,
    status: "todo",
    percent: 0,
    role: "backend",
    x: 0,
    y: 0,
    w: 220,
    h: 64,
  };
}

function view(
  id: string,
  parent: string | undefined,
  kind: NodeView["node"]["kind"],
): NodeView {
  return {
    node: {
      id,
      project_id: SAMPLE_PROJECT_ID,
      ...(parent != null ? { parent } : {}),
      kind,
      title: id,
      description: "",
      stack: [],
      paths: [],
      decisions: [],
      order: 0,
      reconciliation_accepted: false,
      created_at: 0,
      updated_at: 0,
    },
    progress: {
      status: "todo",
      percent: 0,
      tasks_total: 0,
      tasks_done: 0,
      hours_total: 0,
      hours_done: 0,
    },
    roles: [],
  };
}
