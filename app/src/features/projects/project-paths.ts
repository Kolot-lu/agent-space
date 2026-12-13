import type { Project } from "../../generated";

export function folderBaseName(path: string): string {
  const trimmed = path.replace(/[/\\]+$/, "");
  const parts = trimmed.split(/[/\\]/);
  return parts[parts.length - 1] ?? "";
}

export function primaryRepoPath(project: Project): string | undefined {
  const path = project.repos[0]?.path;
  if (path == null || path === "") {
    return undefined;
  }
  return path;
}
