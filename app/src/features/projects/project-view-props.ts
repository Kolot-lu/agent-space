import type { ProjectIconCache } from "../../api";
import type { Project, ProjectId } from "../../generated";

/** Shared props for the Projects table and grid. */
export type ProjectsViewProps = {
  readonly projects: readonly Project[];
  readonly currentProjectId?: ProjectId | null;
  readonly onOpen?: (project: Project) => void;
  readonly iconCache?: ProjectIconCache;
  readonly imageDataById?: Readonly<Record<string, string>>;
};

/** One row/card in either Projects view. */
export type ProjectItemProps = {
  readonly project: Project;
  readonly selected: boolean;
  readonly onOpen?: (project: Project) => void;
  readonly iconCache?: ProjectIconCache;
  readonly imageData?: string;
};

/** Whether `id` is the open project. */
export function isCurrentProject(
  currentProjectId: ProjectId | null | undefined,
  id: ProjectId,
): boolean {
  return currentProjectId != null && currentProjectId === id;
}

/** Builds {@link ProjectItemProps} from list props and a project. */
export function projectItemProps(
  view: ProjectsViewProps,
  project: Project,
): ProjectItemProps {
  return {
    project,
    selected: isCurrentProject(view.currentProjectId, project.id),
    onOpen: view.onOpen,
    iconCache: view.iconCache,
    imageData: view.imageDataById?.[project.id],
  };
}
