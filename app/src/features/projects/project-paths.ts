import type { Project } from "../../generated";

export function folderBaseName(path: string): string {
  const trimmed = path.replace(/[/\\]+$/, "");
  const parts = trimmed.split(/[/\\]/);
  return parts[parts.length - 1] ?? "";
}

export function primaryRepoPath(project: Project): string | undefined {
  const flagged = project.repos.find((repo) => repo.primary === true);
  const path = (flagged ?? project.repos.find(() => true))?.path;
  if (path == null || path === "") {
    return undefined;
  }
  return path;
}
