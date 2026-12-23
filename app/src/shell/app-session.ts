import { signal } from "nsh";
import process from "process";
import {
  type ConnStatus,
  type DaemonClient,
  type ProjectIconCache,
} from "../api";
import { createCommandsStore } from "../features/commands";
import { createProviderSetupStore } from "../features/providers";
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
import { createNotifiedDevices } from "./notifications/session-notify";
import { LOCAL_DEVICE } from "./devices/model";
import { createProjectDevices } from "./project-devices";
import { connectDaemon } from "./session-connect";
import { loadDoctor } from "./session-loads";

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
  const providerSetup = createProviderSetupStore();
  const commands = createCommandsStore();
  const sessions = createSessionsStore();
  const limits = createLimitsSession();
  const accountUsage = createAccountUsageSession();
  const usage = createUsageSession();
  const doctorState = { report, doctorError, doctorLoading, providers };
  const devices = createNotifiedDevices({
    localName: process.platform === "darwin" ? "This Mac" : "This computer",
    localClient: () => localClient(),
    localVersion: () => localVersion(),
    onMismatch: (id, client) => void updates.hub.mismatches.begin(id, client),
    onMatch: (id) => updates.hub.mismatches.clear(id),
  }, () => ({ projects, projectDeviceNote: projectDevices.note, openProject: openWorkspace,
    openAgent: pending.openAgent, openDevices: () => openSettings("devices") }));
  const projectDevices = createProjectDevices({
    entries: () => devices.registry.entries(),
    clientOf: (id) => devices.registry.client(id),
    filter: () => devices.filter(),
    projects,
    projectsError,
    projectsLoading,
  });
  const clientBinding = createClientBinding({
    iconCache,
    providerSetup,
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
    reconnect: () => connectSession(),
    getClient: () => localClient(),
  });
  const updates = createUpdatesSession();
  const pending = createPendingBindings((provider) => limits.firstAgentId(provider));
  const pendingPermissionCount = pending.count;
  const quickSwitcherOpen = signal(false);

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
    void devices.refresh().then(() => projectDevices.loadAll());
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

  function goToProjects(): void {
    createFollowUpError.set(null);
    projectSettingsSection.set(null);
    openMemory.set(false);
    screen.set("projects");
    pending.reset();
    quickSwitcherOpen.set(false);
    refreshProjects();
  }

  function openSettings(section: AppSettingsSection = "models"): void {
    settingsSection.set(section);
    projectSettingsSection.set(null);
    openMemory.set(false);
    screen.set("settings");
  }

  function openWorkspace(
    project: Project,
    view: { section?: ProjectSettingsSection | null; memory?: boolean } = {},
  ): void {
    createFollowUpError.set(null);
    activateDevice(projectDevices.deviceOf(project.id));
    currentProjectId.set(project.id);
    projectSettingsSection.set(view.section ?? null);
    openMemory.set(view.memory ?? false);
    screen.set("workspace");
    pending.reset();
    quickSwitcherOpen.set(false);
  }

  const openProject = (project: Project): void => openWorkspace(project);
  const openProjectStorage = (project: Project): void =>
    openWorkspace(project, { section: "storage" });
  const openProjectMemory = (project: Project): void =>
    openWorkspace(project, { memory: true });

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
    currentProjectId.set(project.id);
    createFollowUpError.set(options.followUpError ?? null);
    projectSettingsSection.set(null);
    screen.set("workspace");
    void projectDevices.loadAll();
  }

  function connectSession(): Promise<void> {
    return connectDaemon({
      ...doctorState,
      status,
      detail,
      daemonMissing,
      projectsError,
      projectsLoading,
      clientRef: localClient,
      onEnsureResult: (result) => {
        outdatedDaemon.applyEnsureResult(result);
      },
      onConnectFailed: (message) => {
        outdatedDaemon.applyConnectFailed(message);
      },
      onMismatch: (client) => {
        void updates.mismatch.begin(client);
      },
      onClientReady: (client, info) => {
        localVersion.set(info.daemonVersion);
        updates.mismatch.clear();
        updates.hub.local.bind(client);
        clientBinding.reset();
        if (activeDevice() === LOCAL_DEVICE) {
          clientRef.set(client);
          clientBinding.bind(client);
        }
        outdatedDaemon.bindClient(client);
        devices.syncWatchers();
        void devices.start().then(() => {
          if (screen() === "projects" || screen() === "workspace") {
            void projectDevices.loadAll();
          }
        });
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
    daemonMissing,
    doctorLoading,
    providers,
    providerSetup,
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
    iconCache,
    outdatedDaemon,
    updates,
    pendingPermissionCount,
    quickSwitcherOpen,
    setPendingPermissionCount: pending.setCount,
    bindOpenFirstPendingPermission: pending.bindOpenFirst,
    openFirstPendingPermission: pending.openFirst,
    bindOpenWaitingAgent: pending.bindOpenAgent,
    openFirstWaitingAgent: pending.openFirstWaiting,
    openAgent: pending.openAgent,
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
