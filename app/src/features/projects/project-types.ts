import type { Project, ProjectId } from "../../generated";

export type PickFolderFn = (title?: string) => Promise<string | null>;

export type CreateProjectInput = {
  readonly name: string;
  readonly path: string;
};

export type ProjectsScreenProps = {
  /** Live or mocked projects; null while the first load has no data yet. */
  readonly projects: readonly Project[] | null;
  /** Daemon / request failure — EmptyState instead of the list. */
  readonly error?: string | null;
  /** True while a list_projects request is in flight. */
  readonly loading?: boolean;
  /** Project marked open in app state. */
  readonly currentProjectId?: ProjectId | null;
  readonly onRefresh?: () => void;
  readonly onOpen?: (project: Project) => void;
  /** Submits create_project; resolve on success, reject/throw with a message on failure. */
  readonly onCreate?: (input: CreateProjectInput) => void | Promise<void>;
  /** Injected for tests; defaults to FolderPicker.pickFolder. */
  readonly pickFolder?: PickFolderFn;
};
