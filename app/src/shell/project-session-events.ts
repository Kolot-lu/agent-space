import type { Event, Project, ProjectId } from "../generated";

type SignalBox<T> = {
  (): T;
  set: (value: T) => void;
};

export type ProjectSessionEventState = {
  readonly projects: SignalBox<Project[] | null>;
  readonly currentProjectId: SignalBox<ProjectId | null>;
  readonly onLeaveDeletedProject: () => void;
};

/**
 * Applies project list events once at session level (not per screen).
 * `project_saved` and coordinator identity edits update the row in place (or append);
 * `project_deleted` drops the row and, if that project is open, leaves to Projects.
 * Icons are invalidated by the icon cache itself.
 */
export function applyProjectSessionEvent(
  event: Event,
  state: ProjectSessionEventState,
): void {
  if (
    event.type === "project_saved" ||
    event.type === "project_identity_changed_by_coordinator"
  ) {
    upsertProject(state.projects, event.project);
    return;
  }
  if (event.type !== "project_deleted") {
    return;
  }
  const id = event.id;
  const list = state.projects();
  if (list != null) {
    state.projects.set(list.filter((project) => project.id !== id));
  }
  if (state.currentProjectId() === id) {
    state.currentProjectId.set(null);
    state.onLeaveDeletedProject();
  }
}

function upsertProject(
  projects: SignalBox<Project[] | null>,
  project: Project,
): void {
  const list = projects();
  if (list == null) {
    projects.set([project]);
    return;
  }
  const known = list.some((item) => item.id === project.id);
  projects.set(
    known
      ? list.map((item) => (item.id === project.id ? project : item))
      : [...list, project],
  );
}
