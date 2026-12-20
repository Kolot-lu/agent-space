import type {
  RuleFileFormat,
  RuleImportCandidate,
  RuleImportSource,
  RuleInput,
} from "../../generated";
import { counted } from "./rules-copy";

export const IMPORT_EMPTY = "No import sources";

export const IMPORT_EMPTY_HINT =
  "Add an AGENTS.md, CLAUDE.md or .cursor/rules/*.mdc to the repo to import its rules.";

export const IMPORT_NOTE =
  "Split into atomic rules. Scope and tags are suggestions; change them after import.";

export const EXPORT_NOTE = "Nothing is written to your repo.";

export const IMPORT_FORMATS: readonly {
  readonly id: RuleFileFormat;
  readonly label: string;
}[] = [
  { id: "agents_md", label: "AGENTS.md" },
  { id: "claude_md", label: "CLAUDE.md" },
  { id: "cursor_mdc", label: ".cursor/rules" },
];

/** Formats that have at least one source, in tab order. */
export function formatsInSources(
  sources: readonly RuleImportSource[],
): RuleFileFormat[] {
  return IMPORT_FORMATS.filter((item) =>
    sources.some((source) => source.format === item.id),
  ).map((item) => item.id);
}

/** Sources of one format, file order. */
export function sourcesOfFormat(
  sources: readonly RuleImportSource[],
  format: RuleFileFormat,
): RuleImportSource[] {
  return sources.filter((source) => source.format === format);
}

/** Tab label for a file format. */
export function formatLabel(format: RuleFileFormat): string {
  return IMPORT_FORMATS.find((item) => item.id === format)?.label ?? format;
}

/** Stable key for a preview row. */
export function candidateKey(
  path: string,
  candidate: RuleImportCandidate,
  index: number,
): string {
  return `${path}:${candidate.line}:${index}`;
}

/** True when hygiene marked the candidate as a duplicate. */
export function hasDuplicate(candidate: RuleImportCandidate): boolean {
  return candidate.issues.some((issue) => issue.kind === "duplicate");
}

/** Keys of candidates that start checked (everything except duplicates). */
export function defaultSelectedKeys(
  path: string,
  candidates: readonly RuleImportCandidate[],
): ReadonlySet<string> {
  const keys = new Set<string>();
  candidates.forEach((candidate, index) => {
    if (!hasDuplicate(candidate)) {
      keys.add(candidateKey(path, candidate, index));
    }
  });
  return keys;
}

/** Unchecked duplicate rows. */
export function duplicatesSkipped(
  path: string,
  candidates: readonly RuleImportCandidate[],
  selected: ReadonlySet<string>,
): number {
  return candidates.filter(
    (candidate, index) =>
      hasDuplicate(candidate) &&
      !selected.has(candidateKey(path, candidate, index)),
  ).length;
}

/** Footer: `N of M selected · K duplicate(s) skipped`. */
export function importFooterLine(
  selected: number,
  total: number,
  skipped: number,
): string {
  return `${selected} of ${total} selected · ${counted(skipped, "duplicate", "duplicates")} skipped`;
}

/** Toast after a successful import. */
export function importedToast(count: number): string {
  if (count === 1) {
    return "1 rule imported";
  }
  return `${count} rules imported`;
}

/** Reason stored on an imported rule. */
export function importReason(path: string, line: number): string {
  return `Imported from ${path}:${line}`;
}

/** Wire input for one selected candidate. */
export function inputFromCandidate(
  path: string,
  candidate: RuleImportCandidate,
): RuleInput {
  return {
    title: candidate.title,
    body: candidate.body,
    scope: candidate.scope,
    tags: [...candidate.tags],
    reason: importReason(path, candidate.line),
  };
}

/** Path and line count next to the source tabs. */
export function sourceMeta(source: RuleImportSource): string {
  return `${source.path} · ${source.lines} lines`;
}

const IMPORT_ROW_PX = 44;
const IMPORT_ISSUE_PX = 28;
const IMPORT_LIST_MAX_PX = 360;

/** List height that hugs a short preview and caps a long one. */
export function importListHeight(
  candidates: readonly { readonly issues: readonly unknown[] }[],
): number {
  const rows = candidates.reduce(
    (sum, candidate) =>
      sum + IMPORT_ROW_PX + (candidate.issues.length > 0 ? IMPORT_ISSUE_PX : 0),
    0,
  );
  return Math.min(IMPORT_LIST_MAX_PX, Math.max(IMPORT_ROW_PX, rows));
}
