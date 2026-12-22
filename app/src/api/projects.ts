import type {
  FolderScan,
  IsolationMode,
  Project,
  ProjectIconInput,
  ProjectId,
  RepoId,
  RepoStatusDto,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Optional fields for {@link createProject}.
 */
export type CreateProjectParams = {
  readonly name: string;
  readonly path: string;
  readonly description?: string;
  readonly icon?: ProjectIconInput;
};

/**
 * Optional identity fields for {@link updateProject}.
 * Pass `description: null` to clear it.
 */
export type UpdateProjectParams = {
  readonly id: ProjectId;
  readonly name?: string;
  readonly description?: string | null;
  readonly icon?: ProjectIconInput;
  /** Absolute zone path, or `null` to clear the override. */
  readonly storage_path?: string | null;
};

/**
 * Lists every project (`list_projects`).
 */
export async function listProjects(client: DaemonClient): Promise<Project[]> {
  const outcome = await client.request({ type: "list_projects" });
  return expectOutput(outcome, "projects", "list_projects").projects;
}

/**
 * Creates a project from a folder (`create_project`).
 */
export async function createProject(
  client: DaemonClient,
  params: CreateProjectParams,
): Promise<Project> {
  const outcome = await client.request({
    type: "create_project",
    name: params.name,
    path: params.path,
    ...(params.description != null ? { description: params.description } : {}),
    ...(params.icon != null ? { icon: params.icon } : {}),
  });
  return expectOutput(outcome, "project", "create_project").project;
}

/**
 * Scans a folder before creating a project (`inspect_folder`).
 */
export async function inspectFolder(
  client: DaemonClient,
  path: string,
): Promise<FolderScan> {
  const outcome = await client.request({ type: "inspect_folder", path });
  return expectOutput(outcome, "folder_scan", "inspect_folder").scan;
}

/**
 * Re-scans project repos (`rescan_project`).
 */
export async function rescanProject(
  client: DaemonClient,
  id: ProjectId,
): Promise<Project> {
  const outcome = await client.request({ type: "rescan_project", id });
  return expectOutput(outcome, "project", "rescan_project").project;
}

/**
 * Replaces the roles of a project repository (`set_repo_roles`).
 */
export async function setRepoRoles(
  client: DaemonClient,
  project: ProjectId,
  repo: RepoId,
  roles: string[],
): Promise<Project> {
  const outcome = await client.request({
    type: "set_repo_roles",
    project,
    repo,
    roles,
  });
  return expectOutput(outcome, "project", "set_repo_roles").project;
}

/**
 * Makes a repository the project's primary repo (`set_primary_repo`).
 */
export async function setPrimaryRepo(
  client: DaemonClient,
  project: ProjectId,
  repo: RepoId,
): Promise<Project> {
  const outcome = await client.request({
    type: "set_primary_repo",
    project,
    repo,
  });
  return expectOutput(outcome, "project", "set_primary_repo").project;
}

/**
 * Adds a git repository that may live outside the project root (`add_repo`).
 */
export async function addRepo(
  client: DaemonClient,
  project: ProjectId,
  path: string,
): Promise<Project> {
  const outcome = await client.request({
    type: "add_repo",
    project,
    path,
  });
  return expectOutput(outcome, "project", "add_repo").project;
}

/**
 * Removes a repository from the project without deleting files (`remove_repo`).
 */
export async function removeRepo(
  client: DaemonClient,
  project: ProjectId,
  repo: RepoId,
): Promise<Project> {
  const outcome = await client.request({
    type: "remove_repo",
    project,
    repo,
  });
  return expectOutput(outcome, "project", "remove_repo").project;
}

/**
 * Dirty file count and ahead/behind versus the last fetch (`get_repo_status`).
 */
export async function getRepoStatus(
  client: DaemonClient,
  project: ProjectId,
): Promise<RepoStatusDto[]> {
  const outcome = await client.request({
    type: "get_repo_status",
    project,
  });
  return expectOutput(outcome, "repo_statuses", "get_repo_status").statuses;
}

/**
 * Sets agent isolation mode (`set_project_isolation`).
 */
export async function setProjectIsolation(
  client: DaemonClient,
  id: ProjectId,
  isolation: IsolationMode,
): Promise<Project> {
  const outcome = await client.request({
    type: "set_project_isolation",
    id,
    isolation,
  });
  return expectOutput(outcome, "project", "set_project_isolation").project;
}

/**
 * Creates the first commit in an empty repo (`create_first_commit`).
 */
export async function createFirstCommit(
  client: DaemonClient,
  id: ProjectId,
  repo: RepoId,
): Promise<Project> {
  const outcome = await client.request({
    type: "create_first_commit",
    id,
    repo,
  });
  return expectOutput(outcome, "project", "create_first_commit").project;
}

/**
 * Updates name, description and/or icon (`update_project`).
 */
export async function updateProject(
  client: DaemonClient,
  params: UpdateProjectParams,
): Promise<Project> {
  const outcome = await client.request({
    type: "update_project",
    id: params.id,
    ...(params.name != null ? { name: params.name } : {}),
    ...(params.description !== undefined
      ? { description: params.description }
      : {}),
    ...(params.icon != null ? { icon: params.icon } : {}),
    ...(params.storage_path !== undefined
      ? { storage_path: params.storage_path }
      : {}),
  });
  return expectOutput(outcome, "project", "update_project").project;
}

/**
 * Uploads a PNG/JPEG as the project icon (`set_project_icon_image`).
 */
export async function setProjectIconImage(
  client: DaemonClient,
  id: ProjectId,
  path: string,
): Promise<Project> {
  const outcome = await client.request({
    type: "set_project_icon_image",
    id,
    path,
  });
  return expectOutput(outcome, "project", "set_project_icon_image").project;
}

/**
 * Reads the project icon PNG as base64 (`get_project_icon`).
 */
export async function getProjectIcon(
  client: DaemonClient,
  id: ProjectId,
): Promise<{ readonly mime: string; readonly data_base64: string }> {
  const outcome = await client.request({ type: "get_project_icon", id });
  const output = expectOutput(outcome, "project_icon", "get_project_icon");
  return { mime: output.mime, data_base64: output.data_base64 };
}

/**
 * Restores the previous identity after a coordinator edit (`undo_project_identity`).
 */
export async function undoProjectIdentity(
  client: DaemonClient,
  id: ProjectId,
): Promise<Project> {
  const outcome = await client.request({ type: "undo_project_identity", id });
  return expectOutput(outcome, "project", "undo_project_identity").project;
}

/**
 * Whether the coordinator may edit identity (`set_project_coordinator_edits`).
 */
export async function setProjectCoordinatorEdits(
  client: DaemonClient,
  id: ProjectId,
  enabled: boolean,
): Promise<Project> {
  const outcome = await client.request({
    type: "set_project_coordinator_edits",
    id,
    enabled,
  });
  return expectOutput(outcome, "project", "set_project_coordinator_edits").project;
}

/**
 * Deletes a project (`delete_project`).
 */
export async function deleteProject(
  client: DaemonClient,
  project: ProjectId,
): Promise<void> {
  const outcome = await client.request({ type: "delete_project", project });
  expectOutput(outcome, "done", "delete_project");
}
