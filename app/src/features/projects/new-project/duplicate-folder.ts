import type { Project } from "../../../generated";

/**
 * Normalises a folder path for exact equality: trim trailing slash(es), keep case.
 * Empty path stays empty.
 */
export function normalizeProjectRoot(path: string): string {
  if (path === "") {
    return "";
  }
  let end = path.length;
  while (end > 1 && (path[end - 1] === "/" || path[end - 1] === "\\")) {
    end -= 1;
  }
  return path.slice(0, end);
}

/**
 * Finds an existing project whose normalised root equals the chosen folder.
 */
export function findProjectByRoot(
  projects: readonly Project[],
  folderPath: string,
): Project | null {
  const target = normalizeProjectRoot(folderPath);
  if (target === "") {
    return null;
  }
  for (const project of projects) {
    if (normalizeProjectRoot(project.root) === target) {
      return project;
    }
  }
  return null;
}
