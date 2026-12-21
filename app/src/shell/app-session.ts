import { signal } from "nsh";
import {
  createProjectIconCache,
  type ConnStatus,
  type DaemonClient,
  type ProjectIconCache,
} from "../api";
import { createCommandsStore } from "../features/commands";
import { createProviderSetupStore } from "../features/providers";
import type { ProjectCreatedOptions } from "../features/projects";
import type {
  AppSettingsSection,
  ProjectSettingsSection,
} from "../features/settings";
import type {
  AgentId,
  DoctorReport,
  Project,
  ProjectId,
  ProviderInfo,
} from "../generated";
import { createAccountUsageSession } from "./account-usage-session";
import { createUsageSession } from "./usage-session";
import { createLimitsSession } from "./limits-session";
import { createOutdatedDaemonController } from "./outdated-daemon";
import { applyProjectSessionEvent } from "./project-session-events";
import { connectDaemon } from "./session-connect";
import { loadDoctor, loadProjects } from "./session-loads";

export type AppScreen =
  | "doctor"
  | "projects"
  | "workspace"
  | "gallery"
  | "settings"
  | "commands";

export type { AppSettingsSection };

/**
 * Connection, provider setup / Doctor / Projects loads, and which screen is shown.
 */
export function createAppSession() {
  const status = signal<ConnStatus>("idle");
  const detail = signal("starting");
  const screen = signal<AppScreen>("doctor");
  const settingsSection = signal<AppSettingsSection>("models");
  const projectSettingsSection = signal<ProjectSettingsSection | null>(null);
  const openMemory = signal(false);
  const report = signal<DoctorReport | null>(null);
  const doctorError = signal<string | null>(null);
  const doctorLoading = signal(true);
  const providers = signal<ProviderInfo[] | null>(null);
  const projects = signal<Project[] | null>(null);
  const projectsError = signal<string | null>(null);
  const projectsLoading = signal(false);
  const currentProjectId = signal<ProjectId | null>(null);
  const createFollowUpError = signal<string | null>(null);
  const clientRef = signal<DaemonClient | null>(null);
  const iconCache = signal<ProjectIconCache | null>(null);
  let unbindIconCache: (() => void) | null = null;
  let unbindProjectEvents: (() => void) | null = null;
  const providerSetup = createProviderSetupStore();
  const commands = createCommandsStore();
  const limits = createLimitsSession();
  const accountUsage = createAccountUsageSession();
  const usage = createUsageSession();
  const doctorState = { report, doctorError, doctorLoading, providers };
  const projectsState = { projects, projectsError, projectsLoading, currentProjectId };
  const outdatedDaemon = createOutdatedDaemonController({
    reconnect: () => connectSession(),
    getClient: () => clientRef(),
  });
  const pendingPermissionCount = signal(0);
  const quickSwitcherOpen = signal(false);
  let openFirstPending: (() => void) | null = null;
  let openWaitingAgent: ((agentId: AgentId) => void) | null = null;

  function requireOpenClient(): DaemonClient | null {
    const client = clientRef();
    if (client == null || client.status !== "open") {
      return null;
    }
    return client;
  }

  function recheckDoctor(): void {
    const client = requireOpenClient();
    if (client == null) {
      doctorLoading.set(false);
      doctorError.set(doctorError() ?? "daemon unreachable");
      return;
    }
    void loadDoctor(doctorState, client);
    void providerSetup.load(client);
  }

  function refreshProjects(): void {
    const client = requireOpenClient();
    if (client == null) {
      projectsError.set(projectsError() ?? "daemon unreachable");
      return;
    }
    void loadProjects(projectsState, client);
  }

  function goToProjects(): void {
    createFollowUpError.set(null);
    projectSettingsSection.set(null);
    openMemory.set(false);
    screen.set("projects");
    pendingPermissionCount.set(0);
    quickSwitcherOpen.set(false);
    openFirstPending = null;
    openWaitingAgent = null;
    refreshProjects();
  }

  function openSettings(section: AppSettingsSection = "models"): void {
    settingsSection.set(section);
    projectSettingsSection.set(null);
    openMemory.set(false);
    screen.set("settings");
  }

  function openProject(project: Project): void {
    createFollowUpError.set(null);
    projectSettingsSection.set(null);
    openMemory.set(false);
    currentProjectId.set(project.id);
    screen.set("workspace");
    pendingPermissionCount.set(0);
    quickSwitcherOpen.set(false);
  }

  function openProjectStorage(project: Project): void {
    createFollowUpError.set(null);
    currentProjectId.set(project.id);
    projectSettingsSection.set("storage");
    openMemory.set(false);
    screen.set("workspace");
    pendingPermissionCount.set(0);
    quickSwitcherOpen.set(false);
  }

  function openProjectMemory(project: Project): void {
    createFollowUpError.set(null);
    currentProjectId.set(project.id);
    projectSettingsSection.set(null);
    openMemory.set(true);
    screen.set("workspace");
    pendingPermissionCount.set(0);
    quickSwitcherOpen.set(false);
  }

  function clearProjectSettingsSection(): void {
    projectSettingsSection.set(null);
  }

  function clearOpenMemory(): void {
    openMemory.set(false);
  }

  function setPendingPermissionCount(count: number): void {
    pendingPermissionCount.set(Math.max(0, count));
  }

  function bindOpenFirstPendingPermission(handler: (() => void) | null): void {
    openFirstPending = handler;
  }

  function openFirstPendingPermission(): void {
    openFirstPending?.();
  }

  function bindOpenWaitingAgent(
    handler: ((agentId: AgentId) => void) | null,
  ): void {
    openWaitingAgent = handler;
  }

  function openFirstWaitingAgent(provider: string): void {
    const agentId = limits.firstAgentId(provider);
    if (agentId == null) {
      return;
    }
    openWaitingAgent?.(agentId);
  }

  function currentProject(): Project | null {
    const id = currentProjectId();
    if (id == null) {
      return null;
    }
    return projects()?.find((p) => p.id === id) ?? null;
  }

  async function onProjectCreated(
    project: Project,
    options: ProjectCreatedOptions,
  ): Promise<void> {
    const existing = projects() ?? [];
    projects.set([...existing.filter((p) => p.id !== project.id), project]);
    currentProjectId.set(project.id);
    createFollowUpError.set(options.followUpError ?? null);
    projectSettingsSection.set(null);
    screen.set("workspace");
    const client = requireOpenClient();
    if (client != null) {
      void loadProjects(projectsState, client);
    }
  }

  function connectSession(): Promise<void> {
    return connectDaemon({
      ...doctorState,
      status,
      detail,
      projectsError,
      projectsLoading,
      clientRef,
      onEnsureResult: (result) => {
        outdatedDaemon.applyEnsureResult(result);
      },
      onConnectFailed: (message) => {
        outdatedDaemon.applyConnectFailed(message);
      },
      onClientReady: (client) => {
        unbindIconCache?.();
        unbindProjectEvents?.();
        const cache = createProjectIconCache(client);
        unbindIconCache = cache.bindEvents(client);
        iconCache.set(cache);
        unbindProjectEvents = client.subscribe((event) => {
          applyProjectSessionEvent(event, {
            projects,
            currentProjectId,
            onLeaveDeletedProject: goToProjects,
          });
        });
        outdatedDaemon.bindClient(client);
        void providerSetup.load(client);
        void commands.loadAll(client);
        void limits.load(client);
        void accountUsage.load(client);
        void usage.load(client);
        if (screen() === "projects" || screen() === "workspace") {
          void loadProjects(projectsState, client);
        }
      },
    });
  }

  return {
    status,
    detail,
    screen,
    settingsSection,
    projectSettingsSection,
    openMemory,
    openSettings,
    openProjectStorage,
    openProjectMemory,
    clearProjectSettingsSection,
    clearOpenMemory,
    report,
    doctorError,
    doctorLoading,
    providers,
    providerSetup,
    commands,
    limits,
    accountUsage,
    usage,
    projects,
    projectsError,
    projectsLoading,
    currentProjectId,
    createFollowUpError,
    clientRef,
    iconCache,
    outdatedDaemon,
    pendingPermissionCount,
    quickSwitcherOpen,
    setPendingPermissionCount,
    bindOpenFirstPendingPermission,
    openFirstPendingPermission,
    bindOpenWaitingAgent,
    openFirstWaitingAgent,
    recheckDoctor,
    refreshProjects,
    goToProjects,
    openProject,
    currentProject,
    onProjectCreated,
    connectDaemon: connectSession,
  };
}

export type AppSession = ReturnType<typeof createAppSession>;
