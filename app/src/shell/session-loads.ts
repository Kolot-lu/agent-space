import { errorMessage, type DaemonClient } from "../api";
import type { CreateProjectInput } from "../features/projects";
import type { DoctorReport, Project, ProjectId, ProviderInfo } from "../generated";

type Sig<T> = {
  (): T;
  set: (value: T) => void;
};

export type DoctorLoadState = {
  readonly report: Sig<DoctorReport | null>;
  readonly doctorError: Sig<string | null>;
  readonly doctorLoading: Sig<boolean>;
  readonly providers?: Sig<ProviderInfo[] | null>;
};

export type ProjectsLoadState = {
  readonly projects: Sig<Project[] | null>;
  readonly projectsError: Sig<string | null>;
  readonly projectsLoading: Sig<boolean>;
  readonly currentProjectId: Sig<ProjectId | null>;
};

export async function loadDoctor(state: DoctorLoadState, client: DaemonClient): Promise<void> {
  state.doctorLoading.set(true);
  state.doctorError.set(null);
  try {
    const outcome = await client.request({ type: "doctor" });
    if (outcome.status === "failure") {
      state.report.set(null);
      state.doctorError.set(outcome.error.message);
      return;
    }
    if (outcome.output.type !== "doctor") {
      state.report.set(null);
      state.doctorError.set(`unexpected doctor outcome: ${outcome.output.type}`);
      return;
    }
    state.report.set(outcome.output.report);
    state.doctorError.set(null);
    await loadProviderCatalog(state, client);
  } catch (error) {
    state.report.set(null);
    state.doctorError.set(errorMessage(error));
  } finally {
    state.doctorLoading.set(false);
  }
}

async function loadProviderCatalog(
  state: DoctorLoadState,
  client: DaemonClient,
): Promise<void> {
  if (state.providers == null) {
    return;
  }
  try {
    const outcome = await client.request({ type: "list_providers" });
    if (outcome.status === "success" && outcome.output.type === "providers") {
      state.providers.set(outcome.output.providers);
    }
  } catch {
    state.providers.set(null);
  }
}

export async function loadProjects(state: ProjectsLoadState, client: DaemonClient): Promise<void> {
  state.projectsLoading.set(true);
  state.projectsError.set(null);
  try {
    const outcome = await client.request({ type: "list_projects" });
    if (outcome.status === "failure") {
      state.projects.set(null);
      state.projectsError.set(outcome.error.message);
      return;
    }
    if (outcome.output.type !== "projects") {
      state.projects.set(null);
      state.projectsError.set(`unexpected projects outcome: ${outcome.output.type}`);
      return;
    }
    state.projects.set(outcome.output.projects);
    state.projectsError.set(null);
  } catch (error) {
    state.projects.set(null);
    state.projectsError.set(errorMessage(error));
  } finally {
    state.projectsLoading.set(false);
  }
}

export async function submitCreateProject(
  state: ProjectsLoadState,
  client: DaemonClient,
  input: CreateProjectInput,
): Promise<void> {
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
  const existing = state.projects() ?? [];
  state.projects.set([...existing.filter((p) => p.id !== created.id), created]);
  state.currentProjectId.set(created.id);
  await loadProjects(state, client);
}
