import type {
  Agent,
  PackSectionKind,
  PackSourceView,
  TaskContextView,
} from "../../generated";
import { formatRelativeTime } from "../memory";
import { formatTokenCount } from "../workspace/token-format";

export { formatTokenCount };

const SECTION_TITLES: Record<PackSectionKind, string> = {
  task: "Task",
  overview: "Overview",
  modules: "Modules",
  code_map: "Code map",
  records: "Records",
  rules: "Rules",
  messages: "Messages",
  skills: "Skills",
};

/**
 * Display name of a pack section kind.
 */
export function sectionTitle(kind: PackSectionKind): string {
  return SECTION_TITLES[kind];
}

/**
 * Section header: name, plus item count when the section has more than one item.
 */
export function sectionHeading(kind: PackSectionKind, itemCount: number): string {
  const title = sectionTitle(kind);
  if (itemCount > 1) {
    return `${title} (${itemCount})`;
  }
  return title;
}

/**
 * First line of pack item text, without the rest of a long body.
 */
export function firstLine(text: string): string {
  const line = text.split("\n")[0] ?? "";
  return line;
}

/**
 * True when the item has more than its first line.
 */
export function isLongItem(text: string): boolean {
  return text.includes("\n");
}

/**
 * Source label shown next to a pack item.
 */
export function sourceLabel(
  source: PackSourceView,
  section: PackSectionKind,
): string {
  switch (source.type) {
    case "task":
      return "task spec";
    case "record":
      return section === "rules" ? "rule" : "memory record";
    case "summary":
      return source.path === ""
        ? "project overview"
        : `folder summary · ${source.path}`;
    case "symbol":
      return `symbol · ${source.path}::${source.qualified}`;
    case "message":
      return "message";
  }
}

/**
 * Intro copy: snapshot vs live rebuild.
 */
export function contextIntro(view: TaskContextView): string {
  const total = formatTokenCount(view.tokens);
  if (view.kind === "live") {
    return `Context now · built just now. ${total} tokens total.`;
  }
  return `Exactly what the agent received when it started, in order. ${total} tokens total.`;
}

/**
 * Who received the snapshot and when, e.g. "given to backend · 2 h ago".
 */
export function givenToCopy(
  view: TaskContextView,
  agents: readonly Agent[],
  nowMs: number,
): string | null {
  if (view.kind !== "at_start" || view.delivered_at == null) {
    return null;
  }
  const when = formatRelativeTime(view.delivered_at, nowMs);
  const name = agentNameOf(view.agent_id, agents);
  if (name == null) {
    return when;
  }
  return `given to ${name} · ${when}`;
}

/**
 * Dropped-item copy when the budget left items out.
 */
export function droppedCopy(dropped: number): string | null {
  if (dropped <= 0) {
    return null;
  }
  return `+${dropped} left out for budget`;
}

/**
 * Stable key for expanding one pack item.
 */
export function itemKey(
  section: PackSectionKind,
  index: number,
  source: PackSourceView,
): string {
  return `${section}:${index}:${sourceKey(source)}`;
}

function sourceKey(source: PackSourceView): string {
  switch (source.type) {
    case "task":
    case "record":
    case "message":
      return source.id;
    case "summary":
      return source.path;
    case "symbol":
      return `${source.path}::${source.qualified}`;
  }
}

function agentNameOf(
  agentId: string | null,
  agents: readonly Agent[],
): string | undefined {
  if (agentId == null) {
    return undefined;
  }
  return agents.find((agent) => agent.id === agentId)?.name;
}
