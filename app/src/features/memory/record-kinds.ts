import type { MemoryKind, SearchKind, SearchMode } from "../../api";
import type { IconName } from "../../ui";

export const RECORD_SEARCH_DEBOUNCE_MS = 250;

export type MemoryChipId =
  | "all"
  | "decision"
  | "fact"
  | "known_issue"
  | "summary"
  | "symbol"
  | "plan";

export type MemoryChip = {
  readonly id: MemoryChipId;
  readonly label: string;
  readonly icon: IconName;
  readonly kinds: readonly SearchKind[];
};

/** Record-only chips while browsing; index chips appear once a query is typed. */
export function visibleMemoryChips(query: string): readonly MemoryChip[] {
  if (query.trim() !== "") {
    return MEMORY_CHIPS;
  }
  return MEMORY_CHIPS.filter(
    (item) => item.id !== "summary" && item.id !== "symbol" && item.id !== "plan",
  );
}

/** True when the chip is only meaningful for a typed search. */
export function isSearchOnlyChip(id: MemoryChipId): boolean {
  return id === "summary" || id === "symbol" || id === "plan";
}

/** Type chips shown on the Memory screen. All sends an empty kinds list. */
export const MEMORY_CHIPS: readonly MemoryChip[] = [
  { id: "all", label: "All", icon: "search", kinds: [] },
  { id: "decision", label: "Decisions", icon: "lightbulb", kinds: ["decision"] },
  { id: "fact", label: "Facts", icon: "book", kinds: ["fact"] },
  {
    id: "known_issue",
    label: "Known issues",
    icon: "bug",
    kinds: ["known_issue"],
  },
  {
    id: "summary",
    label: "Module summaries",
    icon: "layers",
    kinds: ["summary"],
  },
  { id: "symbol", label: "Code symbols", icon: "code", kinds: ["symbol"] },
  { id: "plan", label: "Plan", icon: "kanban", kinds: ["plan"] },
];

export const ADD_RECORD_KINDS: readonly {
  readonly value: MemoryKind;
  readonly label: string;
}[] = [
  { value: "decision", label: "Decision" },
  { value: "fact", label: "Fact" },
  { value: "known_issue", label: "Known issue" },
];

const KIND_LABEL: Record<SearchKind, string> = {
  decision: "Decision",
  contract: "Contract",
  fact: "Fact",
  known_issue: "Known issue",
  learning: "Learning",
  rule: "Rule",
  symbol: "Symbol",
  summary: "Module summary",
  plan: "Plan",
};

const KIND_ICON: Record<SearchKind, IconName> = {
  decision: "lightbulb",
  contract: "file",
  fact: "book",
  known_issue: "bug",
  learning: "file",
  rule: "file",
  symbol: "code",
  summary: "layers",
  plan: "kanban",
};

/** Display label for a search or record kind. */
export function kindLabel(kind: SearchKind | MemoryKind): string {
  return KIND_LABEL[kind];
}

/** Search-mode copy for a `search_memory` result. */
export function recordSearchModeLabel(mode: SearchMode): string {
  if (mode === "hybrid") {
    return "Meaning + keyword";
  }
  return "Keyword only";
}

/** Icon for a search or record kind. */
export function kindIcon(kind: SearchKind | MemoryKind): IconName {
  return KIND_ICON[kind];
}

/** True when the hit is an authored record the inspector can edit. */
export function isRecordHit(kind: SearchKind, recordId?: string | null): boolean {
  return (
    recordId != null &&
    recordId !== "" &&
    kind !== "symbol" &&
    kind !== "summary" &&
    kind !== "plan"
  );
}

/** True when the hit has no screen to open yet. */
export function isStaticHit(kind: SearchKind): boolean {
  return kind === "plan";
}

/** Chip count: All sums every kind; other chips read their own count. */
export function chipCount(
  chip: MemoryChip,
  counts: readonly { readonly kind: SearchKind; readonly count: number }[],
): number {
  if (chip.id === "all") {
    return counts.reduce((sum, row) => sum + row.count, 0);
  }
  const match = counts.find((row) => row.kind === chip.id);
  return match?.count ?? 0;
}

/** Stable identity for a search hit. */
export function hitKey(hit: {
  readonly kind: SearchKind;
  readonly record_id?: string | null;
  readonly path?: string | null;
  readonly title: string;
}): string {
  if (hit.record_id != null && hit.record_id !== "") {
    return hit.record_id;
  }
  return `${hit.kind}:${hit.path ?? ""}:${hit.title}`;
}
