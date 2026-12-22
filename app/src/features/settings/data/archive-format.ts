import type { ArchivePreview, ImportMode, ProjectPreview } from "../../../generated";

const ENTITIES_PER_PROJECT = 12;

/** Joins a folder and a file name with the separator the folder already uses. */
export function joinPath(folder: string, name: string): string {
  const trimmed = folder.trim();
  const sep = trimmed.includes("\\") && !trimmed.includes("/") ? "\\" : "/";
  const base = trimmed.endsWith("/") || trimmed.endsWith("\\") ? trimmed : `${trimmed}${sep}`;
  return `${base}${name.trim()}`;
}

/** Last path segment, for showing a file next to its folder. */
export function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] ?? path;
}

/** Folder part of a path (no trailing separator). */
export function folderOf(path: string): string {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return cut <= 0 ? path : path.slice(0, cut);
}

/** `agentspace-YYYY-MM-DD.agentspace`, the default export file name. */
export function defaultArchiveName(date: Date): string {
  const pad = (value: number): string => String(value).padStart(2, "0");
  const day = `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
  return `agentspace-${day}.agentspace`;
}

/** Adds the extension when the typed name has none. */
export function withArchiveExtension(name: string): string {
  const trimmed = name.trim();
  return trimmed.endsWith(".agentspace") ? trimmed : `${trimmed}.agentspace`;
}

/**
 * Overall export progress, 0–99. The daemon reports files, not totals, so the part of the
 * current project is estimated from how many entity files it has started.
 */
export function exportPercent(
  index: number,
  total: number,
  entitiesStarted: number,
): number {
  if (total <= 0) {
    return 0;
  }
  const within = Math.min(entitiesStarted / ENTITIES_PER_PROJECT, 0.95);
  return Math.min(99, Math.round((((index - 1) + within) / total) * 100));
}

/** Rows of one entity file in a preview project, or 0. */
export function countOf(project: ProjectPreview, file: string): number {
  return project.counts.find((entry) => entry.file === file)?.rows ?? 0;
}

function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

/** `140 tasks, 38 rules` for a set of preview projects. */
export function contentSummary(projects: readonly ProjectPreview[]): string {
  const sum = (file: string): number =>
    projects.reduce((total, project) => total + countOf(project, file), 0);
  return `${plural(sum("tasks.jsonl"), "task", "tasks")}, ${plural(sum("rules.jsonl"), "rule", "rules")}`;
}

/** What the chosen modes will do, in the voice of the design's dry-run line. */
export function dryRunSummary(
  preview: ArchivePreview,
  modes: Readonly<Record<string, ImportMode>>,
): string {
  const chosen = (mode: ImportMode): ProjectPreview[] =>
    preview.projects.filter((project) => (modes[project.id] ?? "copy") === mode);
  const copy = chosen("copy");
  const merge = chosen("merge");
  const replace = chosen("replace");
  const parts: string[] = [];
  const added = [...copy, ...merge.filter((p) => !p.id_conflict), ...replace.filter((p) => !p.id_conflict)];
  if (added.length > 0) {
    parts.push(`adds ${plural(added.length, "project", "projects")}, ${contentSummary(added)}`);
  }
  if (merge.some((project) => project.id_conflict)) {
    const names = merge.filter((project) => project.id_conflict).map((project) => project.name);
    parts.push(`merges into ${names.join(", ")} (rows already there are kept)`);
  }
  if (replace.some((project) => project.id_conflict)) {
    const names = replace.filter((project) => project.id_conflict).map((project) => project.name);
    parts.push(`replaces ${names.join(", ")} · your current data is backed up first`);
  }
  if (parts.length === 0) {
    return "nothing will be imported.";
  }
  const untouched = copy.length > 0 && merge.length === 0 && replace.length === 0;
  return `${parts.join(" · ")}${untouched ? ". Nothing on this computer is changed." : "."}`;
}

/** One-line hint under the mode switch, as in the design. */
export function modeHint(name: string, mode: ImportMode): string {
  switch (mode) {
    case "merge":
      return `Adds new tasks, rules and memory to your ${name}. Keeps yours when both changed.`;
    case "replace":
      return `Your ${name} is backed up, then replaced by the one in the file.`;
    case "skip":
      return `${name} is left out.`;
    default:
      return `Imports as a new copy of ${name}. Your ${name} is not touched.`;
  }
}
