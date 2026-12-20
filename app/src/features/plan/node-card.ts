import type { CanvasRenderingContext2D } from "nsh";
import { token } from "nsh";
import type { PlanMapNode } from "../../api";
import { statusToken } from "../../ui";
import { collapseChipBox, TOGGLE_SIZE } from "./hit-test";
import { planStatusKind, planStatusLabel } from "./plan-status";

export type NodeDrawState = {
  readonly selected: boolean;
  readonly focused: boolean;
  readonly isNew: boolean;
  readonly dimmed: boolean;
  readonly collapsed: boolean;
  readonly hiddenCount: number;
  readonly hasChildren: boolean;
};

export function drawNodeCard(
  cx: CanvasRenderingContext2D,
  node: PlanMapNode,
  state: NodeDrawState,
): void {
  cx.save();
  cx.globalAlpha = state.dimmed ? 0.28 : 1;
  const fill = node.kind === "product" ? token("surface-2") : token("card");
  cx.fillStyle = fill;
  cx.strokeStyle = state.selected || state.focused ? token("accent") : token("border");
  cx.lineWidth = state.selected || state.focused ? 2 : 1;
  cx.beginPath();
  cx.roundRect(node.x, node.y, node.w, node.h, 8);
  cx.fill();
  cx.stroke();

  drawRing(cx, node);
  const textX = node.x + 46;
  const textW = node.w - 56;
  cx.fillStyle = token("card-foreground");
  cx.font = node.kind === "product" ? "700 13px system-ui" : "600 13px system-ui";
  cx.textAlign = "left";
  cx.textBaseline = "middle";
  cx.fillText(node.title, textX, node.y + 24, textW);

  const status = planStatusLabel(node.status);
  const role = node.role !== "" ? ` · ${node.role}` : "";
  cx.fillStyle = token("muted-foreground");
  cx.font = "11px system-ui";
  cx.fillText(`${status}${role}`, textX, node.y + 42, textW);

  if (state.isNew) {
    drawNewMark(cx, node);
  }
  if (state.hasChildren) {
    drawCollapseChip(cx, node, state);
  }
  cx.restore();
}

function drawRing(cx: CanvasRenderingContext2D, node: PlanMapNode): void {
  const cx0 = node.x + 23;
  const cy0 = node.y + node.h / 2;
  const radius = 11;
  const color = token(statusToken(planStatusKind(node.status)).colorToken);
  cx.lineWidth = 3.5;
  cx.lineCap = "round";
  cx.strokeStyle = token("surface-3");
  cx.beginPath();
  cx.arc(cx0, cy0, radius, 0, Math.PI * 2);
  cx.stroke();
  const sweep = (Math.max(0, Math.min(100, node.percent)) / 100) * Math.PI * 2;
  if (typeof color === "string") {
    cx.strokeStyle = color;
  }
  cx.beginPath();
  cx.arc(cx0, cy0, radius, -Math.PI / 2, -Math.PI / 2 + sweep);
  cx.stroke();
  cx.fillStyle = token("foreground");
  cx.font = "600 8.5px system-ui";
  cx.textAlign = "center";
  cx.textBaseline = "middle";
  cx.fillText(String(Math.round(node.percent)), cx0, cy0 + 0.5);
}

function drawNewMark(cx: CanvasRenderingContext2D, node: PlanMapNode): void {
  const label = "New";
  cx.font = "600 10px system-ui";
  const width = cx.measureText(label).width + 10;
  const x = node.x + node.w - width - 8;
  const y = node.y - 9;
  cx.fillStyle = token("accent-soft");
  cx.beginPath();
  cx.roundRect(x, y, width, 17, 5);
  cx.fill();
  cx.fillStyle = token("accent");
  cx.textAlign = "center";
  cx.textBaseline = "middle";
  cx.fillText(label, x + width / 2, y + 9);
}

function drawCollapseChip(
  cx: CanvasRenderingContext2D,
  node: PlanMapNode,
  state: NodeDrawState,
): void {
  const chip = collapseChipBox(node, state.collapsed, state.hiddenCount);
  cx.fillStyle = token("surface");
  cx.strokeStyle = token("border");
  cx.lineWidth = 1;
  cx.beginPath();
  cx.roundRect(chip.x, chip.y, chip.w, chip.h, TOGGLE_SIZE / 2);
  cx.fill();
  cx.stroke();
  cx.fillStyle = token("muted-foreground");
  cx.textAlign = "center";
  cx.textBaseline = "middle";
  if (state.collapsed) {
    cx.font = "600 10px system-ui";
    cx.fillText(`+${state.hiddenCount}`, chip.x + chip.w / 2, chip.y + chip.h / 2);
    return;
  }
  const cx0 = chip.x + chip.w / 2;
  const cy0 = chip.y + chip.h / 2;
  cx.strokeStyle = token("muted-foreground");
  cx.lineWidth = 1.5;
  cx.lineCap = "round";
  cx.beginPath();
  cx.moveTo(cx0 - 4, cy0);
  cx.lineTo(cx0 + 4, cy0);
  cx.stroke();
}
