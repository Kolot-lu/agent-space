import { signal } from "nsh";
import type { AppSettingsSection, ProjectSettingsSection } from "../features/settings";
import type { Project, ProjectId } from "../generated";
import type { RecentProjects } from "./sidebar/recent-projects";

/** Every screen of the app. Only `starting` and `welcome` render without the sidebar shell. */
export type AppScreen =
  | "starting"
  | "welcome"
  | "doctor"
  | "projects"
  | "workspace"
  | "gallery"
  | "settings"
  | "commands";

type Settable<T> = { (): T; set: (value: T) => void };

export type AppNavigationDeps = {
  readonly screen: Settable<AppScreen>;
  readonly settingsSection: Settable<AppSettingsSection>;
  readonly projectSettingsSection: Settable<ProjectSettingsSection | null>;
  readonly openMemory: Settable<boolean>;
  readonly createFollowUpError: Settable<string | null>;
  readonly currentProjectId: Settable<ProjectId | null>;
  readonly quickSwitcherOpen: Settable<boolean>;
  readonly recent: RecentProjects;
  /** Clears the permission bindings of the workspace being left. */
  readonly resetPending: () => void;
  /** The welcome screen was left. */
  readonly markWelcomeSeen: () => void;
  readonly refreshProjects: () => void;
  /** Makes the project's device the one the workspace talks to. */
  readonly activateProjectDevice: (project: Project) => void;
};

/**
 * Moves between screens. The open project stays open (and its sidebar section with it) while an
 * app page such as Projects or Settings fills the main area.
 */
export function createAppNavigation(deps: AppNavigationDeps) {
  /** The sidebar "+" asked for the New project sheet. */
  const newProjectRequested = signal(false);

  function leavePage(next: AppScreen): void {
    deps.markWelcomeSeen();
    deps.projectSettingsSection.set(null);
    deps.openMemory.set(false);
    deps.screen.set(next);
  }

  function goToProjects(): void {
    deps.createFollowUpError.set(null);
    leavePage("projects");
    deps.quickSwitcherOpen.set(false);
    deps.refreshProjects();
  }

  function newProject(): void {
    goToProjects();
    newProjectRequested.set(true);
  }

  function openSettings(section: AppSettingsSection = "models"): void {
    deps.settingsSection.set(section);
    leavePage("settings");
  }

  const openProviders = (): void => leavePage("doctor");
  const openCommands = (): void => leavePage("commands");
  const openGallery = (): void => leavePage("gallery");

  /** Back to the open project's panes (sidebar project item, agent links). */
  function showWorkspace(): void {
    if (deps.currentProjectId() != null && deps.screen() !== "workspace") {
      deps.screen.set("workspace");
    }
  }

  function openWorkspace(
    project: Project,
    view: { section?: ProjectSettingsSection | null; memory?: boolean } = {},
  ): void {
    deps.createFollowUpError.set(null);
    if (deps.currentProjectId() !== project.id) {
      deps.resetPending();
    }
    deps.activateProjectDevice(project);
    deps.recent.touch(project.id);
    deps.currentProjectId.set(project.id);
    deps.projectSettingsSection.set(view.section ?? null);
    deps.openMemory.set(view.memory ?? false);
    deps.markWelcomeSeen();
    deps.screen.set("workspace");
    deps.quickSwitcherOpen.set(false);
  }

  return {
    newProjectRequested,
    goToProjects,
    newProject,
    openSettings,
    openProviders,
    openCommands,
    openGallery,
    showWorkspace,
    openWorkspace,
    openProject: (project: Project): void => openWorkspace(project),
    openProjectStorage: (project: Project): void => openWorkspace(project, { section: "storage" }),
    openProjectMemory: (project: Project): void => openWorkspace(project, { memory: true }),
  };
}
