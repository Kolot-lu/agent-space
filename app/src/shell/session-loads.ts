import { errorMessage, listProjects, type DaemonClient } from "../api";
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

/**
 * Loads the Doctor report and, alongside it, the provider catalog. The catalog never waits
 * for Doctor, so the provider cards still render while Doctor is slow or fails.
 */
export async function loadDoctor(state: DoctorLoadState, client: DaemonClient): Promise<void> {
  await Promise.all([loadDoctorReport(state, client), loadProviderCatalog(state, client)]);
}

async function loadDoctorReport(state: DoctorLoadState, client: DaemonClient): Promise<void> {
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
    const projects = await listProjects(client);
    state.projects.set(projects);
    state.projectsError.set(null);
  } catch (error) {
    state.projects.set(null);
    state.projectsError.set(errorMessage(error));
  } finally {
    state.projectsLoading.set(false);
  }
}
