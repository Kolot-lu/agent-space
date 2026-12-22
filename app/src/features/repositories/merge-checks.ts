import type { MergeCheckDto, ProjectRepo } from "../../generated";

export const MAX_MERGE_CHECKS = 10;
export const MERGE_CHECK_NAME_MAX = 40;
export const MERGE_CHECK_ARGV_MAX = 32;

export type MergeCheckDraft = {
  readonly name: string;
  readonly argv: string;
};

/** Draft rows from a repository's stored merge checks. */
export function draftsFromRepo(repo: ProjectRepo): MergeCheckDraft[] {
  return (repo.merge_checks ?? []).map((check) => ({
    name: check.name,
    argv: check.argv.join(" "),
  }));
}

/** Splits a command line into argv items. */
export function parseArgv(text: string): string[] {
  return text
    .trim()
    .split(/\s+/)
    .filter((item) => item !== "");
}

/** Client-side merge-check validation matching the daemon rules. */
export function validateMergeChecks(
  drafts: readonly MergeCheckDraft[],
): string | null {
  if (drafts.length > MAX_MERGE_CHECKS) {
    return "A repository can have at most 10 merge checks.";
  }
  const names = new Set<string>();
  for (const draft of drafts) {
    const name = draft.name.trim();
    if (name.length === 0 || name.length > MERGE_CHECK_NAME_MAX) {
      return "Each check name must be 1–40 characters.";
    }
    if (names.has(name)) {
      return "Check names must be unique.";
    }
    names.add(name);
    const argv = parseArgv(draft.argv);
    if (argv.length === 0 || argv.length > MERGE_CHECK_ARGV_MAX) {
      return "Each check needs 1–32 non-empty arguments.";
    }
  }
  return null;
}

/** Wire DTOs from validated drafts. */
export function checksToDto(
  drafts: readonly MergeCheckDraft[],
): MergeCheckDto[] {
  return drafts.map((draft) => ({
    name: draft.name.trim(),
    argv: parseArgv(draft.argv),
  }));
}
