import { signal } from "nsh";
import type { ConnStatus, DaemonClient } from "../api";
import { createProviderSetupStore } from "../features/providers";
import type { CreateProjectInput } from "../features/projects";
import type { DoctorReport, Project, ProjectId, ProviderInfo } from "../generated";
import { connectDaemon } from "./session-connect";
import { loadDoctor, loadProjects, submitCreateProject } from "./session-loads";

export type AppScreen = "doctor" | "projects" | "workspace" | "gallery" | "settings";

/**
 * Connection, provider setup / Doctor / Projects loads, and which screen is shown.
 */
export function createAppSession() {
  const status = signal<ConnStatus>("idle");
  const detail = signal("starting");
  const screen = signal<AppScreen>("doctor");
  const report = signal<DoctorReport | null>(null);
  const doctorError = signal<string | null>(null);
  const doctorLoading = signal(true);
  const providers = signal<ProviderInfo[] | null>(null);
  const projects = signal<Project[] | null>(null);
  const projectsError = signal<string | null>(null);
  const projectsLoading = signal(false);
  const currentProjectId = signal<ProjectId | null>(null);
  const clientRef = signal<DaemonClient | null>(null);
  const providerSetup = createProviderSetupStore();
  const doctorState = { report, doctorError, doctorLoading, providers };
  const projectsState = { projects, projectsError, projectsLoading, currentProjectId };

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
    screen.set("projects");
    refreshProjects();
  }

  function openProject(project: Project): void {
    currentProjectId.set(project.id);
    screen.set("workspace");
  }

  function currentProject(): Project | null {
    const id = currentProjectId();
    if (id == null) {
      return null;
    }
    return projects()?.find((p) => p.id === id) ?? null;
  }

  async function createProject(input: CreateProjectInput): Promise<void> {
    const client = requireOpenClient();
    if (client == null) {
      throw new Error("daemon unreachable");
    }
    await submitCreateProject(projectsState, client, input);
    screen.set("workspace");
  }

  return {
    status,
    detail,
    screen,
    report,
    doctorError,
    doctorLoading,
    providers,
    providerSetup,
    projects,
    projectsError,
    projectsLoading,
    currentProjectId,
    clientRef,
    recheckDoctor,
    refreshProjects,
    goToProjects,
    openProject,
    currentProject,
    createProject,
    connectDaemon: () =>
      connectDaemon({
        ...doctorState,
        status,
        detail,
        projectsError,
        projectsLoading,
        clientRef,
        onClientReady: (client) => {
          void providerSetup.load(client);
        },
      }),
  };
}

export type AppSession = ReturnType<typeof createAppSession>;
