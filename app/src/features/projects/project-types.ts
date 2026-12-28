import type { DaemonClient, ProjectIconCache } from "../../api";
import type { Project, ProjectId } from "../../generated";

export type PickFolderFn = (title?: string) => Promise<string | null>;

/** Options passed with a newly created project back to the shell. */
export type ProjectCreatedOptions = {
  readonly openFeed: boolean;
  readonly followUpError?: string;
};

/** Shell callback after the sheet finishes create (and optional follow-ups). */
export type OnProjectCreated = (
  project: Project,
  options: ProjectCreatedOptions,
) => void | Promise<void>;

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
  /** Daemon client for inspect / create / follow-ups inside the sheet. */
  readonly client?: DaemonClient | null;
  /** Opens the project (and Feed) after create; surfaces follow-up errors. */
  readonly onCreated?: OnProjectCreated;
  /** Injected for tests; defaults to FolderPicker.pickFolder. */
  readonly pickFolder?: PickFolderFn;
  /** Session icon cache for `kind: "image"` tiles. */
  readonly iconCache?: ProjectIconCache;
  /** Pre-resolved data URLs keyed by project id (tests / screenshots). */
  readonly imageDataById?: Readonly<Record<string, string>>;
  /** Known devices; the picker and the project badges show only with more than one. */
  readonly devices?: readonly ProjectDevice[];
  /** Device a project lives on (for the badge). */
  readonly deviceOfProject?: (project: Project) => ProjectDevice | undefined;
  /** Device a new project is created on. */
  readonly targetDevice?: string;
  readonly onTargetDeviceChange?: (device: string) => void;
  /** Client of a device, for browsing and creating there. */
  readonly clientFor?: (device: string) => DaemonClient | null;
  /** When true, the New project sheet opens (sidebar "+"); `onOpenCreateApplied` resets it. */
  readonly openCreate?: boolean;
  readonly onOpenCreateApplied?: () => void;
};

/** A device a project can live on, as the projects screen shows it. */
export type ProjectDevice = {
  readonly id: string;
  readonly name: string;
  readonly remote: boolean;
  readonly online: boolean;
  /** This computer may only look at the device's projects. */
  readonly viewOnly?: boolean;
};
