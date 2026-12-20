import type { NodeStatus, PlanNodeKind } from "../../generated";
import type { StatusKind } from "../../ui";

export function planStatusKind(status: NodeStatus): StatusKind {
  if (status === "done") {
    return "done";
  }
  if (status === "in_progress") {
    return "running";
  }
  if (status === "needs_you") {
    return "waiting";
  }
  return "todo";
}

export function planStatusLabel(status: NodeStatus): string {
  if (status === "done") {
    return "Done";
  }
  if (status === "in_progress") {
    return "In progress";
  }
  if (status === "needs_you") {
    return "Needs you";
  }
  return "Todo";
}

export function planKindLabel(kind: PlanNodeKind): string {
  if (kind === "product") {
    return "product";
  }
  if (kind === "area") {
    return "area";
  }
  if (kind === "module") {
    return "module";
  }
  return "feature";
}

export function focusedNodeLabel(node: {
  readonly title: string;
  readonly kind: PlanNodeKind;
  readonly percent: number;
  readonly status: NodeStatus;
  readonly role: string;
}): string {
  const role = node.role !== "" ? `, ${node.role}` : "";
  return `${node.title}, ${planKindLabel(node.kind)}, ${Math.round(node.percent)} % done, ${planStatusLabel(node.status).toLowerCase()}${role}`;
}
