import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import {
  createDaemonClient,
  defaultDaemonDataDir,
  ensureDaemonRunning,
  errorMessage,
  loadOrCreateUiToken,
  type ConnStatus,
  type DaemonClient,
} from "./src/api";
import type { DoctorReport, Project, ProjectId } from "./src/generated";
import { DoctorScreen } from "./src/features/doctor";
import { GalleryScreen } from "./src/features/gallery/gallery-screen";
import {
  ProjectsScreen,
  type CreateProjectInput,
} from "./src/features/projects";
import { ModelsSettingsScreen } from "./src/features/settings";
import { WorkspaceScreen } from "./src/features/workspace";
import { Button, EmptyState, Mark, Panel } from "./src/ui";

type AppScreen = "doctor" | "projects" | "workspace" | "gallery" | "settings";

/**
 * Shell: daemon client + Doctor first-run → Projects; gallery stays a dev escape hatch.
 */
function App() {
  const status = signal<ConnStatus>("idle");
  const detail = signal("starting");
  const screen = signal<AppScreen>("doctor");
  const report = signal<DoctorReport | null>(null);
  const doctorError = signal<string | null>(null);
  const doctorLoading = signal(false);
  const projects = signal<Project[] | null>(null);
  const projectsError = signal<string | null>(null);
  const projectsLoading = signal(false);
  const currentProjectId = signal<ProjectId | null>(null);
  const clientRef = signal<DaemonClient | null>(null);

  async function loadDoctor(client: DaemonClient): Promise<void> {
    doctorLoading.set(true);
    doctorError.set(null);
    try {
      const outcome = await client.request({ type: "doctor" });
      if (outcome.status === "failure") {
        report.set(null);
        doctorError.set(outcome.error.message);
        return;
      }
      if (outcome.output.type !== "doctor") {
        report.set(null);
        doctorError.set(`unexpected doctor outcome: ${outcome.output.type}`);
        return;
      }
      report.set(outcome.output.report);
      doctorError.set(null);
    } catch (error) {
      report.set(null);
      doctorError.set(errorMessage(error));
    } finally {
      doctorLoading.set(false);
    }
  }

  async function loadProjects(client: DaemonClient): Promise<void> {
    projectsLoading.set(true);
    projectsError.set(null);
    try {
      const outcome = await client.request({ type: "list_projects" });
      if (outcome.status === "failure") {
        projects.set(null);
        projectsError.set(outcome.error.message);
        return;
      }
      if (outcome.output.type !== "projects") {
        projects.set(null);
        projectsError.set(`unexpected projects outcome: ${outcome.output.type}`);
        return;
      }
      projects.set(outcome.output.projects);
      projectsError.set(null);
    } catch (error) {
      projects.set(null);
      projectsError.set(errorMessage(error));
    } finally {
      projectsLoading.set(false);
    }
  }

  void (async () => {
    try {
      const dataDir = defaultDaemonDataDir();
      const token = await loadOrCreateUiToken(dataDir);
      detail.set("ensuring daemon");
      await ensureDaemonRunning({ dataDir, token });
      const client = createDaemonClient({
        token,
        onStatus: (next) => {
          status.set(next);
          if (next === "closed" || next === "error") {
            doctorError.set(doctorError() ?? "daemon connection lost");
            projectsError.set(projectsError() ?? "daemon connection lost");
          }
        },
        onError: (error) => {
          detail.set(`${error.kind}: ${error.message}`);
          doctorError.set(error.message);
          projectsError.set(error.message);
        },
        onWelcome: (info) => {
          detail.set(`daemon ${info.daemonVersion}`);
          void loadDoctor(client);
        },
      });
      clientRef.set(client);
      client.start();
    } catch (error) {
      status.set("error");
      const message = errorMessage(error);
      detail.set(message);
      doctorError.set(message);
      projectsError.set(message);
      doctorLoading.set(false);
      projectsLoading.set(false);
    }
  })();

  function recheckDoctor(): void {
    const client = clientRef();
    if (client == null || client.status !== "open") {
      doctorError.set(doctorError() ?? "daemon unreachable");
      return;
    }
    void loadDoctor(client);
  }

  function refreshProjects(): void {
    const client = clientRef();
    if (client == null || client.status !== "open") {
      projectsError.set(projectsError() ?? "daemon unreachable");
      return;
    }
    void loadProjects(client);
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
    const client = clientRef();
    if (client == null || client.status !== "open") {
      throw new Error("daemon unreachable");
    }
    const outcome = await client.request({
      type: "create_project",
      name: input.name,
      path: input.path,
    });
    if (outcome.status === "failure") {
      throw new Error(outcome.error.message);
    }
    if (outcome.output.type !== "project") {
      throw new Error(`unexpected create outcome: ${outcome.output.type}`);
    }
    const created = outcome.output.project;
    const existing = projects() ?? [];
    projects.set([...existing.filter((p) => p.id !== created.id), created]);
    currentProjectId.set(created.id);
    await loadProjects(client);
    screen.set("workspace");
  }

  return (
    <View class="flex-1 bg-background">
      <Panel class="mx-4 mt-3 px-3 py-2 flex-row items-center gap-3" elevated>
        <Mark size={16} />
        <Text class="text-[13px] font-semibold text-foreground" testID="app-title">
          Kolot Agent Space
        </Text>
        <Text testID="conn-status" class="text-[12px] text-muted-foreground">
          status: {status()}
        </Text>
        <Text testID="conn-detail" class="text-[12px] text-fg-3 flex-1 truncate">
          {detail()}
        </Text>
        <If when={screen() !== "doctor"}>
          <Button
            icon="doctor"
            label="Doctor"
            size="sm"
            variant="ghost"
            testID="nav-doctor"
            onPress={() => screen.set("doctor")}
          />
        </If>
        <If when={screen() !== "settings"}>
          <Button
            icon="sliders"
            label="Settings"
            size="sm"
            variant="ghost"
            testID="nav-settings"
            onPress={() => screen.set("settings")}
          />
        </If>
        <If when={screen() !== "gallery"}>
          <Button
            label="Gallery"
            size="sm"
            variant="ghost"
            testID="nav-gallery"
            onPress={() => screen.set("gallery")}
          />
        </If>
      </Panel>
      <If when={screen() === "doctor"}>
        <DoctorScreen
          report={report()}
          error={doctorError()}
          loading={doctorLoading()}
          onRecheck={recheckDoctor}
          onContinue={goToProjects}
        />
      </If>
      <If when={screen() === "projects"}>
        <ProjectsScreen
          projects={projects()}
          error={projectsError()}
          loading={projectsLoading()}
          currentProjectId={currentProjectId()}
          onRefresh={refreshProjects}
          onOpen={openProject}
          onCreate={createProject}
        />
      </If>
      <If when={screen() === "workspace"}>
        {() => {
          const project = currentProject();
          const client = clientRef();
          if (project == null || client == null) {
            return (
              <View testID="workspace-missing" class="flex-1 items-center justify-center">
                <Text class="text-[13px] text-muted-foreground">No project open</Text>
              </View>
            );
          }
          return (
            <WorkspaceScreen
              project={project}
              client={client}
              onBack={goToProjects}
              onDoctor={() => screen.set("doctor")}
            />
          );
        }}
      </If>
      <If when={screen() === "gallery"}>
        <GalleryScreen />
      </If>
      <If when={screen() === "settings"}>
        {() => {
          const client = clientRef();
          if (client == null) {
            return (
              <EmptyState
                testID="settings-unavailable"
                title="Daemon unreachable"
                description="Model settings open once the daemon is connected."
              />
            );
          }
          return <ModelsSettingsScreen client={client} />;
        }}
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <App />
  </Window>
));
