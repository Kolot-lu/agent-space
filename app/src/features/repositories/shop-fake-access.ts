import type { Signal } from "nsh";
import type { Command, Project, ProjectRepo } from "../../generated";
import type { FakeReply } from "../tooling/tooling-fake";

/** Replaces the write/read role lists of one repo and answers with the project. */
export function patchRepo(
  project: Signal<Project>,
  repo: string,
  patch: Partial<Pick<ProjectRepo, "roles" | "readers" | "denied">>,
): FakeReply {
  const next = {
    ...project(),
    repos: project().repos.map((item) =>
      item.id === repo ? { ...item, ...patch } : item,
    ),
  };
  project.set(next);
  return { type: "project", project: next };
}

/**
 * `set_repo_access` moves the role between roles / readers / denied, `reset_repo_access`
 * takes it out of all three; either can fail.
 */
export function setAccess(
  project: Signal<Project>,
  error: string | undefined,
  command: Extract<Command, { type: "set_repo_access" | "reset_repo_access" }>,
): FakeReply {
  if (error != null) {
    return { fail: error };
  }
  const repo = project().repos.find((item) => item.id === command.repo);
  const without = (list?: string[]) =>
    (list ?? []).filter((role) => role !== command.role);
  const access = command.type === "set_repo_access" ? command.access : null;
  const add = (on: boolean, list?: string[]) =>
    on ? [...without(list), command.role] : without(list);
  return patchRepo(project, command.repo, {
    roles: add(access === "write", repo?.roles),
    readers: add(access === "read", repo?.readers),
    denied: add(access === "none", repo?.denied),
  });
}
