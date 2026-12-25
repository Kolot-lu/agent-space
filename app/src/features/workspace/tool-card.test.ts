import { expect, test } from "nsh/test";
import { kindEvent } from "./transcript-test-helpers";
import type { ToolKind } from "../../generated";
import {
  buildTranscriptItems,
  describeTool,
  humanizeToolName,
  isBareOk,
  type TranscriptItem,
  toolOutputLines,
  toolResultToggleLabel,
} from "./transcript";

type ToolItem = Extract<TranscriptItem, { type: "tool" }>;

function tool(title: string, toolKind: ToolKind, extra: Partial<ToolItem> = {}) {
  return { title, toolKind, ...extra };
}

test("run card shows the description above the command", () => {
  expect(describeTool(tool("ls -la", "execute", { description: "List files" }))).toEqual({
    family: "run",
    label: "Run",
    subject: "List files",
    command: "ls -la",
  });
});

test("run card without a description shows just the command", () => {
  expect(describeTool(tool("cargo test -p orders", "execute"))).toEqual({
    family: "run",
    label: "Run",
    command: "cargo test -p orders",
  });
  expect(describeTool(tool("Terminal", "execute"))).toEqual({
    family: "run",
    label: "Run command",
  });
});

test("read card carries the path and line range", () => {
  expect(describeTool(tool("Read /repo/a.ts (1 - 50)", "read"))).toEqual({
    family: "read",
    label: "Read",
    subject: "/repo/a.ts (1 - 50)",
  });
  expect(describeTool(tool("Read File", "read")).label).toBe("Read file");
});

test("edit card carries path and diff stats from the structured fields", () => {
  expect(describeTool(tool("Edit /repo/a.ts", "edit", { added: 12, removed: 3 }))).toEqual({
    family: "edit",
    label: "Edit",
    subject: "/repo/a.ts",
    added: 12,
    removed: 3,
  });
  expect(describeTool(tool("Preparing file…", "edit"))).toEqual({
    family: "edit",
    label: "Edit file",
  });
});

test("kas tools get readable labels, unknown ones fall back", () => {
  const label = (title: string) => describeTool(tool(title, "other")).label;
  expect(label("kas: set_role_model")).toBe("Set model for role");
  expect(label("kas: list_models")).toBe("List models");
  expect(label("kas: propose_settings_change")).toBe("Propose settings change");
  expect(label("kas: get_forge_status")).toBe("Get forge status");
  expect(describeTool(tool("github: list_issues", "other"))).toEqual({
    family: "mcp",
    label: "github · List issues",
  });
  expect(humanizeToolName("set_role_model")).toBe("Set role model");
});

test("other tools keep their title; a bare ok is recognised", () => {
  expect(describeTool(tool("ToolSearch", "other"))).toEqual({
    family: "other",
    label: "ToolSearch",
  });
  expect(isBareOk(" OK\n")).toBe(true);
  expect(isBareOk("ok then")).toBe(false);
});

test("later tool_call events for one id refresh the row and keep earlier extras", () => {
  const items = buildTranscriptItems([
    kindEvent(1, { type: "tool_call", call_id: "c1", title: "Terminal", tool_kind: "execute" }),
    kindEvent(2, {
      type: "tool_call",
      call_id: "c1",
      title: "ls",
      tool_kind: "other",
      description: "List files",
    }),
    kindEvent(3, { type: "tool_call", call_id: "c1", title: "ls", tool_kind: "other" }),
    kindEvent(4, { type: "tool_result", call_id: "c1", status: "completed", output: "a\nb" }),
  ]);
  expect(items).toHaveLength(1);
  expect(items[0]).toEqual({
    type: "tool",
    id: "1",
    callId: "c1",
    title: "ls",
    toolKind: "execute",
    description: "List files",
    status: "completed",
    output: "a\nb",
  });
});

test("long command output collapses with a result toggle", () => {
  const output = Array.from({ length: 220 }, (_, i) => `line ${i}`).join("\n");
  const parts = toolOutputLines(output);
  expect(parts.isCollapsible).toBe(true);
  expect(toolResultToggleLabel(false, false, parts.lines.length)).toBe(
    "Show result (220 lines)",
  );
  expect(toolResultToggleLabel(false, true, 220)).toBe("Hide result");
  expect(toolResultToggleLabel(true, false, 5)).toBe("Show diff (5 lines)");
  expect(toolOutputLines("a\nb").isCollapsible).toBe(false);
});
