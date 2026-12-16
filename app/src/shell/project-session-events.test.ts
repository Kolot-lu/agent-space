import { expect, test } from "nsh/test";
import type { Event, Project, ProjectId } from "../generated";
import { applyProjectSessionEvent } from "./project-session-events";

const PROJECT_A: Project = {
  id: "11111111-1111-4111-8111-111111111111",
  name: "alpha",
  created_at: 1,
  root: "/tmp/alpha",
  icon: { kind: "monogram" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [],
};

const PROJECT_B: Project = {
  id: "22222222-2222-4222-8222-222222222222",
  name: "beta",
  created_at: 2,
  root: "/tmp/beta",
  icon: { kind: "monogram" },
  isolation: "in_place",
  coordinator_can_edit_identity: true,
  repos: [],
};

function box<T>(initial: T): { (): T; set: (value: T) => void } {
  let value = initial;
  const read = () => value;
  read.set = (next: T) => {
    value = next;
  };
  return read;
}

function applyDeleted(
  current: ProjectId | null,
): {
  projects: { (): Project[] | null; set: (value: Project[] | null) => void };
  currentProjectId: { (): ProjectId | null; set: (value: ProjectId | null) => void };
  left: () => boolean;
} {
  const projects = box<Project[] | null>([PROJECT_A, PROJECT_B]);
  const currentProjectId = box<ProjectId | null>(current);
  let left = false;
  applyProjectSessionEvent(
    { type: "project_deleted", id: PROJECT_A.id } satisfies Event,
    {
      projects,
      currentProjectId,
      onLeaveDeletedProject: () => {
        left = true;
      },
    },
  );
  return { projects, currentProjectId, left: () => left };
}

test("project_deleted removes the project from the list", () => {
  const result = applyDeleted(PROJECT_B.id);
  expect(result.projects()?.map((p) => p.id)).toEqual([PROJECT_B.id]);
  expect(result.currentProjectId()).toBe(PROJECT_B.id);
  expect(result.left()).toBe(false);
});

test("project_deleted of the open project goes to Projects", () => {
  const result = applyDeleted(PROJECT_A.id);
  expect(result.projects()?.map((p) => p.id)).toEqual([PROJECT_B.id]);
  expect(result.currentProjectId()).toBe(null);
  expect(result.left()).toBe(true);
});

function applySaved(projects: { (): Project[] | null; set: (value: Project[] | null) => void }, project: Project): void {
  applyProjectSessionEvent(
    { type: "project_saved", project } satisfies Event,
    {
      projects,
      currentProjectId: box<ProjectId | null>(null),
      onLeaveDeletedProject: () => undefined,
    },
  );
}

test("project_saved updates a known project in place, keeping the order", () => {
  const projects = box<Project[] | null>([PROJECT_A, PROJECT_B]);
  const renamed = { ...PROJECT_A, name: "alpha-renamed" };
  applySaved(projects, renamed);
  expect(projects()).toEqual([renamed, PROJECT_B]);
});

test("project_saved appends a new project", () => {
  const projects = box<Project[] | null>([PROJECT_A]);
  applySaved(projects, PROJECT_B);
  expect(projects()).toEqual([PROJECT_A, PROJECT_B]);
});

test("project_identity_changed_by_coordinator upserts like project_saved", () => {
  const projects = box<Project[] | null>([PROJECT_A, PROJECT_B]);
  const updated = {
    ...PROJECT_A,
    description: "Set by coordinator",
    icon: { kind: "emoji" as const, emoji: "🚀", color: "blue" as const },
  };
  applyProjectSessionEvent(
    {
      type: "project_identity_changed_by_coordinator",
      project: updated,
    } satisfies Event,
    {
      projects,
      currentProjectId: box<ProjectId | null>(PROJECT_A.id),
      onLeaveDeletedProject: () => undefined,
    },
  );
  expect(projects()).toEqual([updated, PROJECT_B]);
});
