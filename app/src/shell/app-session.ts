import { signal } from "nsh";
import {
  type ConnStatus,
  type DaemonClient,
  type ProjectIconCache,
} from "../api";
import { createCommandsStore } from "../features/commands";
import { createGitSetupStore, createProviderSetupStore } from "../features/providers";
import { createSessionsStore } from "../features/sessions";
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
import { createUpdatesSession } from "./updates-session";
import { applyProjectSessionEvent } from "./project-session-events";
import { createPendingBindings } from "./pending-bindings";
import { createClientBinding } from "./client-binding";
import { createDeviceIconCaches } from "./device-icon-caches";
import { createNotifiedDevices } from "./notifications/session-notify";
import { LOCAL_DEVICE } from "./devices/model";
import { createProjectDevices } from "./project-devices";
import { createSessionConnector } from "./session-connector";
import { loadDoctor } from "./session-loads";
import { createStartScreen } from "./start-screen-session";
import { createBackgroundSession, nshQuitApp, type QuitApp } from "./background";
import type { DeviceSessionOptions } from "./devices/device-session";
import { createAppNavigation, type AppScreen } from "./app-navigation";
import { createRecentProjects } from "./sidebar/recent-projects";

export type { AppScreen } from "./app-navigation";
export type { AppSettingsSection };

/**
 * Connection, provider setup / Doctor / Projects loads, and which screen is shown.
 */
export function createAppSession(
  quitApp: QuitApp = nshQuitApp(),
  /** Test seam: replaces `kas connect` and the clients of other devices. */
  deviceSeams: Pick<DeviceSessionOptions, "connect" | "createClient"> = {},
  /** Test seam: replaces the system's notifications and storage. */
  notifyPorts: Parameters<typeof createNotifiedDevices>[2] = {},
) {
  const status = signal<ConnStatus>("idle");
  const detail = signal("starting");
  const screen = signal<AppScreen>("starting");
  const settingsSection = signal<AppSettingsSection>("models");
  const projectSettingsSection = signal<ProjectSettingsSection | null>(null);
  const openMemory = signal(false);
  const report = signal<DoctorReport | null>(null);
  const doctorError = signal<string | null>(null);
  const daemonMissing = signal<string | null>(null);
  const doctorLoading = signal(true);
  const providers = signal<ProviderInfo[] | null>(null);
  const projects = signal<Project[] | null>(null);
  const projectsError = signal<string | null>(null);
  const projectsLoading = signal(false);
  const currentProjectId = signal<ProjectId | null>(null);
  const createFollowUpError = signal<string | null>(null);
  /** Client of the device the open screen works on. */
  const clientRef = signal<DaemonClient | null>(null);
  const localClient = signal<DaemonClient | null>(null);
  const localVersion = signal<string | null>(null);
  const activeDevice = signal<string>(LOCAL_DEVICE);
  const newProjectDevice = signal<string>(LOCAL_DEVICE);
  const iconCache = signal<ProjectIconCache | null>(null);
  const providerSetup = createProviderSetupStore({ onLoaded: () => start.settle() });
  const gitSetup = createGitSetupStore();
  const commands = createCommandsStore();
  const sessions = createSessionsStore();
  const limits = createLimitsSession();
  const accountUsage = createAccountUsageSession();
  const usage = createUsageSession();
  const doctorState = { report, doctorError, doctorLoading, providers };
  const devices = createNotifiedDevices({
    ...deviceSeams,
    localName: "This computer",
    localClient: () => localClient(),
    localVersion: () => localVersion(),
    onMismatch: (id, client) => void updates.hub.mismatches.begin(id, client),
    onMatch: (id) => {
      // A device that is back: its icons that failed are asked for again.
      icons.reconnected(id);
      iconCache.set(icons.view());
      updates.hub.mismatches.clear(id);
      void projectDevices.loadAll();
    },
  }, () => ({ projects, projectDeviceNote: projectDevices.note, openProject: openWorkspace,
    openAgent: pending.openAgent, openQuestion: pending.openQuestion, openDevices: () => openSettings("devices") }), notifyPorts);
  const projectDevices = createProjectDevices({
    entries: () => devices.registry.entries(),
    clientOf: (id) => devices.registry.client(id),
    filter: () => devices.filter(),
    projects,
    projectsError,
    projectsLoading,
  });
  const icons = createDeviceIconCaches({
    deviceOf: (project) => projectDevices.deviceOf(project),
    clientOf: (id) => devices.registry.client(id),
  });
  const clientBinding = createClientBinding({
    icons,
    iconCache,
    providerSetup,
    gitSetup,
    commands,
    sessions,
    limits,
    accountUsage,
    usage,
    onEvent: (event, client) => {
      if (event.type === "project_saved") {
        projectDevices.note(event.project, client.device ?? LOCAL_DEVICE);
      }
      applyProjectSessionEvent(event, {
        projects,
        currentProjectId,
        onLeaveDeletedProject: goToProjects,
      });
    },
  });
  const outdatedDaemon = createOutdatedDaemonController({
    reconnect: (connect) => connectSession(connect),
    getClient: () => localClient(),
  });
  const updates = createUpdatesSession({ localClient: () => localClient() });
  const pending = createPendingBindings((provider) => limits.firstAgentId(provider));
  const pendingPermissionCount = pending.count;
  const quickSwitcherOpen = signal(false);
  const recentProjects = createRecentProjects();
  const background = createBackgroundSession({
    localClient: () => localClient(),
    reconnect: () => connectSession(),
    app: quitApp,
  });

  const start = createStartScreen({ screen, status, daemonMissing, providerSetup, refreshProjects });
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
    void gitSetup.load(client);
  }

  function refreshProjects(): void {
    void devices.refresh().then(() => {
      if (devices.registry.entry(activeDevice()) == null) {
        leaveRemovedDevice();
      }
      if (devices.registry.entry(newProjectDevice()) == null) {
        newProjectDevice.set(LOCAL_DEVICE);
      }
      return projectDevices.loadAll();
    });
  }

  /** The open project's device was removed: the workspace goes back to this computer. */
  function leaveRemovedDevice(): void {
    currentProjectId.set(null);
    pending.reset();
    activateDevice(LOCAL_DEVICE);
  }

  /** Makes `device` the one the workspace talks to. */
  function activateDevice(device: string): void {
    const client = devices.registry.client(device);
    activeDevice.set(device);
    if (client != null) {
      clientRef.set(client);
      clientBinding.bind(client);
    }
  }

  const nav = createAppNavigation({
    screen,
    settingsSection,
    projectSettingsSection,
    openMemory,
    createFollowUpError,
    currentProjectId,
    quickSwitcherOpen,
    recent: recentProjects,
    resetPending: () => pending.reset(),
    markWelcomeSeen: () => start.markSeen(),
    refreshProjects,
    activateProjectDevice: (project) => activateDevice(projectDevices.deviceOf(project.id)),
  });
  const { goToProjects, openSettings, openWorkspace } = nav;
  const clearProjectSettingsSection = (): void => projectSettingsSection.set(null);
  const clearOpenMemory = (): void => openMemory.set(false);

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
    projectDevices.note(project, newProjectDevice());
    activateDevice(newProjectDevice());
    recentProjects.touch(project.id);
    pending.reset();
    currentProjectId.set(project.id);
    createFollowUpError.set(options.followUpError ?? null);
    projectSettingsSection.set(null);
    screen.set("workspace");
    void projectDevices.loadAll();
  }

  const connectSession = createSessionConnector({
    doctorState,
    status: start.observe(status),
    detail,
    daemonMissing: start.observe(daemonMissing),
    projectsError,
    projectsLoading,
    localClient,
    localVersion,
    activeDevice,
    clientRef,
    screen,
    outdatedDaemon,
    updates,
    clientBinding,
    devices,
    projectDevices,
    background,
  });

  return {
    status,
    detail,
    screen,
    settingsSection,
    projectSettingsSection,
    openMemory,
    nav,
    recentProjects,
    openSettings,
    openProjectStorage: nav.openProjectStorage,
    openProjectMemory: nav.openProjectMemory,
    clearProjectSettingsSection,
    clearOpenMemory,
    report,
    doctorError,
    daemonMissing,
    doctorLoading,
    providers,
    providerSetup,
    gitSetup,
    commands,
    sessions,
    limits,
    accountUsage,
    usage,
    projects,
    visibleProjects: projectDevices.visible,
    projectDevice: projectDevices.deviceOf,
    projectDeviceNote: projectDevices.note,
    devices,
    activeDevice,
    newProjectDevice,
    activateDevice,
    projectsError,
    projectsLoading,
    currentProjectId,
    createFollowUpError,
    clientRef,
    /** Client of this device's daemon (the connector sets it; harnesses may too). */
    localClient,
    iconCache,
    outdatedDaemon,
    background,
    updates,
    pendingPermissionCount,
    quickSwitcherOpen,
    bindPendingPermissionCount: pending.bindCount,
    bindOpenFirstPendingPermission: pending.bindOpenFirst,
    openFirstPendingPermission: pending.openFirst,
    bindOpenWaitingAgent: pending.bindOpenAgent,
    openFirstWaitingAgent: pending.openFirstWaiting,
    openAgent: pending.openAgent,
    openQuestion: pending.openQuestion,
    questionToOpen: pending.question,
    targetToOpen: pending.target,
    clearTargetToOpen: pending.clearTarget,
    /** Open a project, then an agent or task in it (from the Commands page). */
    openProjectTarget: (project: Project["id"], kind: "agent" | "task", id: string): void => {
      const found = projects()?.find((p) => p.id === project);
      if (found == null) {
        return;
      }
      nav.openProject(found);
      pending.openTarget({ kind, id });
    },
    clearQuestionToOpen: pending.clearQuestion,
    recheckDoctor,
    refreshProjects,
    goToProjects,
    openProject: nav.openProject,
    currentProject,
    onProjectCreated,
    connectDaemon: connectSession,
  };
}

export type AppSession = ReturnType<typeof createAppSession>;
