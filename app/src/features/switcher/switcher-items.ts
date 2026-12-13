import type { Agent, AgentId, AgentStatus, Task, TaskId, TaskStatus } from "../../generated";
import { mapAgentStatus } from "../workspace/agent-status";
import { sortAgents } from "../workspace/sort-agents";

export type SwitcherScreenId = "feed" | "tasks" | "messages" | "settings";

export type SwitcherActionId = "new-agent";

export type SwitcherItem =
  | {
      readonly kind: "screen";
      readonly id: SwitcherScreenId;
      readonly label: string;
      readonly group: "Screens";
      readonly keywords: readonly string[];
    }
  | {
      readonly kind: "action";
      readonly id: SwitcherActionId;
      readonly label: string;
      readonly group: "Actions";
      readonly keywords: readonly string[];
    }
  | {
      readonly kind: "agent";
      readonly id: AgentId;
      readonly label: string;
      readonly role: string;
      readonly status: AgentStatus;
      readonly group: "Agents";
      readonly keywords: readonly string[];
      readonly shortcut?: string;
    }
  | {
      readonly kind: "task";
      readonly id: TaskId;
      readonly label: string;
      readonly statusLabel: string;
      readonly group: "Tasks";
      readonly keywords: readonly string[];
    };

const SCREEN_ITEMS: readonly SwitcherItem[] = [
  {
    kind: "screen",
    id: "feed",
    label: "Feed",
    group: "Screens",
    keywords: ["home", "coordinator"],
  },
  {
    kind: "screen",
    id: "tasks",
    label: "Tasks",
    group: "Screens",
    keywords: ["board", "kanban"],
  },
  {
    kind: "screen",
    id: "messages",
    label: "Messages",
    group: "Screens",
    keywords: ["mailbox", "inbox"],
  },
  {
    kind: "screen",
    id: "settings",
    label: "Settings",
    group: "Screens",
    keywords: ["models", "roles", "agents"],
  },
];

const ACTION_ITEMS: readonly SwitcherItem[] = [
  {
    kind: "action",
    id: "new-agent",
    label: "New agent",
    group: "Actions",
    keywords: ["spawn", "create", "worker"],
  },
];

/**
 * Builds switcher rows: Screens, Actions, Agents (sidebar order), then Tasks.
 */
export function buildSwitcherItems(
  agents: readonly Agent[],
  tasks: readonly Task[],
): SwitcherItem[] {
  const agentItems: SwitcherItem[] = sortAgents(agents).map((agent, index) => ({
    kind: "agent" as const,
    id: agent.id,
    label: agent.name,
    role: agent.role,
    status: agent.status,
    group: "Agents" as const,
    keywords: [agent.role, agent.kind, mapAgentStatus(agent.status).label],
    shortcut: index < 9 ? `mod+${index + 1}` : undefined,
  }));
  const taskItems: SwitcherItem[] = [...tasks]
    .sort((a, b) => a.title.localeCompare(b.title, undefined, { sensitivity: "base" }))
    .map((task) => ({
      kind: "task" as const,
      id: task.id,
      label: task.title,
      statusLabel: taskStatusLabel(task.status),
      group: "Tasks" as const,
      keywords: [task.role, taskStatusLabel(task.status)],
    }));
  return [...SCREEN_ITEMS, ...ACTION_ITEMS, ...agentItems, ...taskItems];
}

/**
 * Case-insensitive substring filter. Empty query keeps every item.
 * Group order (Screens → Actions → Agents → Tasks) and within-group order are preserved.
 */
export function filterSwitcherItems(
  items: readonly SwitcherItem[],
  query: string,
): SwitcherItem[] {
  const needle = query.trim().toLowerCase();
  if (needle.length === 0) {
    return [...items];
  }
  return items.filter((item) => itemMatches(item, needle));
}

function itemMatches(item: SwitcherItem, needle: string): boolean {
  if (item.label.toLowerCase().includes(needle)) {
    return true;
  }
  if (item.kind === "agent" && item.role.toLowerCase().includes(needle)) {
    return true;
  }
  if (item.kind === "task" && item.statusLabel.toLowerCase().includes(needle)) {
    return true;
  }
  return item.keywords.some((word) => word.toLowerCase().includes(needle));
}

function taskStatusLabel(status: TaskStatus): string {
  switch (status.type) {
    case "todo":
      return "Todo";
    case "in_progress":
      return "In progress";
    case "review":
      return "Review";
    case "done":
      return "Done";
    case "blocked":
      return "Blocked";
    default: {
      const _exhaustive: never = status;
      return _exhaustive;
    }
  }
}

/** Stable command id for a switcher row (unique across kinds). */
export function switcherCommandId(item: SwitcherItem): string {
  return `${item.kind}:${item.id}`;
}

/** Parses a command id back into a switcher selection target. */
export function parseSwitcherCommandId(
  commandId: string,
):
  | { readonly kind: "screen"; readonly id: SwitcherScreenId }
  | { readonly kind: "action"; readonly id: SwitcherActionId }
  | { readonly kind: "agent"; readonly id: AgentId }
  | { readonly kind: "task"; readonly id: TaskId }
  | null {
  const sep = commandId.indexOf(":");
  if (sep < 0) {
    return null;
  }
  const kind = commandId.slice(0, sep);
  const id = commandId.slice(sep + 1);
  if (
    kind === "screen" &&
    (id === "feed" || id === "tasks" || id === "messages" || id === "settings")
  ) {
    return { kind: "screen", id };
  }
  if (kind === "action" && id === "new-agent") {
    return { kind: "action", id };
  }
  if (kind === "agent" && id.length > 0) {
    return { kind: "agent", id: id as AgentId };
  }
  if (kind === "task" && id.length > 0) {
    return { kind: "task", id: id as TaskId };
  }
  return null;
}
