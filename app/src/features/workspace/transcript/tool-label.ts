import type { TranscriptItem } from "./types";

type ToolItem = Extract<TranscriptItem, { readonly type: "tool" }>;

/** What a tool call looks like as a card: a family, a readable label and its details. */
export type ToolCard = {
  readonly family: "run" | "read" | "edit" | "kas" | "mcp" | "other";
  /** Short readable title ("Read", "Edit", "Set model for role", …). */
  readonly label: string;
  /** Main subject: file path (with line range), or the command's description. */
  readonly subject?: string;
  /** The shell command for a run card. */
  readonly command?: string;
  readonly added?: number;
  readonly removed?: number;
};

/**
 * Readable labels for kas's own MCP tools. The one place that maps tool names to text; tools not
 * listed fall back to their name in sentence case.
 */
export const KAS_TOOL_LABELS: Readonly<Record<string, string>> = {
  whoami: "Who am I",
  list_agents: "List agents",
  list_models: "List models",
  list_providers: "List providers",
  list_tasks: "List tasks",
  list_skills: "List skills",
  list_messages: "List messages",
  list_checkpoints: "List checkpoints",
  list_commands: "List commands",
  get_my_task: "Get my task",
  get_task_context: "Get task context",
  get_project_overview: "Get project overview",
  get_model_settings: "Get model settings",
  get_my_settings: "Get my settings",
  set_role_model: "Set model for role",
  set_project_models: "Set project models",
  set_task_plan: "Set task plan",
  set_permission_mode: "Set permission mode",
  propose_settings_change: "Propose settings change",
  propose_rule: "Propose rule",
  spawn_agent: "Start agent",
  read_inbox: "Read inbox",
  post_status: "Post status",
  report_progress: "Report progress",
  ask_coordinator: "Ask coordinator",
  escalate_question: "Escalate question",
  search_memory: "Search memory",
  get_code_map: "Get code map",
  remember: "Save to memory",
  run_command: "Run command",
};

const GENERIC_TITLES = new Set(["Terminal", "Read File", "Preparing file…", ""]);
const MCP_TITLE = /^([A-Za-z0-9_.-]+): ([a-z0-9_]+)$/;
const PATH_VERB = /^(Read|Edit|Write|Delete|Move)( File)?\s*/;

/** "set_role_model" → "Set role model". */
export function humanizeToolName(name: string): string {
  const text = name.replace(/^mcp__/, "").split(/[_:]+/).filter((w) => w !== "").join(" ");
  return text === "" ? name : text.charAt(0).toUpperCase() + text.slice(1);
}

/** Builds the card for a tool call from its (plain) title, kind and structured extras. */
export function describeTool(
  item: Pick<ToolItem, "title" | "toolKind" | "description" | "added" | "removed">,
): ToolCard {
  const { title, toolKind } = item;
  if (toolKind === "execute") {
    return describeRun(title, item.description);
  }
  const named = MCP_TITLE.exec(title);
  if (named != null && toolKind === "other") {
    return describeMcp(named[1]!, named[2]!);
  }
  if (toolKind === "read") {
    return pathCard("read", "Read", item);
  }
  if (toolKind === "edit" || toolKind === "delete" || toolKind === "move") {
    const verb = toolKind === "delete" ? "Delete" : toolKind === "move" ? "Move" : "Edit";
    return pathCard("edit", verb, item);
  }
  return { family: "other", label: title === "" ? "Tool call" : title };
}

/** True for a result body that only repeats the status pill. */
export function isBareOk(output: string): boolean {
  return output.trim().toLowerCase() === "ok";
}

function describeRun(title: string, description: string | undefined): ToolCard {
  if (GENERIC_TITLES.has(title)) {
    return { family: "run", label: "Run command" };
  }
  return description == null
    ? { family: "run", label: "Run", command: title }
    : { family: "run", label: "Run", subject: description, command: title };
}

function describeMcp(server: string, tool: string): ToolCard {
  if (server === "kas") {
    return { family: "kas", label: KAS_TOOL_LABELS[tool] ?? humanizeToolName(tool) };
  }
  return { family: "mcp", label: `${server} · ${humanizeToolName(tool)}` };
}

function pathCard(
  family: "read" | "edit",
  verb: string,
  item: Pick<ToolItem, "title" | "added" | "removed">,
): ToolCard {
  const subject = GENERIC_TITLES.has(item.title) ? "" : item.title.replace(PATH_VERB, "");
  const card: ToolCard = subject === ""
    ? { family, label: `${verb} file` }
    : { family, label: verb, subject };
  return item.added == null
    ? card
    : { ...card, added: item.added, removed: item.removed ?? 0 };
}
