import { expect, test } from "nsh/test";
import type { Outcome, Project } from "../generated";
import { exchange, expectDaemonFailure, openedClient } from "./fake-client";
import {
  createFirstCommit,
  createProject,
  deleteProject,
  getProjectIcon,
  inspectFolder,
  listProjects,
  rescanProject,
  setProjectCoordinatorEdits,
  setProjectIconImage,
  setProjectIsolation,
  undoProjectIdentity,
  updateProject,
} from "./projects";

const PROJECT_ID = "11111111-1111-4111-8111-111111111111";
const REPO_ID = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

const SAMPLE: Project = {
  id: PROJECT_ID,
  name: "shop-api",
  created_at: 1_700_000_000_000,
  root: "/tmp/shop-api",
  description: "Orders API",
  icon: { kind: "monogram" },
  isolation: "worktrees",
  coordinator_can_edit_identity: true,
  repos: [
    {
      id: REPO_ID,
      name: "main",
      path: "/tmp/shop-api",
      default_branch: "main",
    },
  ],
};

function projectOk(project: Project = SAMPLE): Outcome {
  return { status: "success", output: { type: "project", project } };
}

test("listProjects requests the catalog and unwraps projects", async () => {
  const { client, socket } = await openedClient();
  const pending = listProjects(client);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "projects", projects: [SAMPLE] },
  });
  expect(command).toEqual({ type: "list_projects" });
  await expect(pending).resolves.toEqual([SAMPLE]);
  client.dispose();
});

test("createProject sends name and path and unwraps the project", async () => {
  const { client, socket } = await openedClient();
  const pending = createProject(client, { name: "shop-api", path: "/tmp/shop-api" });
  const command = await exchange(socket, pending, projectOk());
  expect(command).toEqual({
    type: "create_project",
    name: "shop-api",
    path: "/tmp/shop-api",
  });
  await expect(pending).resolves.toEqual(SAMPLE);
  client.dispose();
});

test("createProject includes optional description and icon", async () => {
  const { client, socket } = await openedClient();
  const icon = { kind: "emoji" as const, emoji: "🛒", color: "green" as const };
  const pending = createProject(client, {
    name: "shop-api",
    path: "/tmp/shop-api",
    description: "Orders API",
    icon,
  });
  const command = await exchange(socket, pending, projectOk());
  expect(command).toEqual({
    type: "create_project",
    name: "shop-api",
    path: "/tmp/shop-api",
    description: "Orders API",
    icon,
  });
  client.dispose();
});

test("inspectFolder unwraps the folder scan", async () => {
  const { client, socket } = await openedClient();
  const scan = {
    root: "/tmp/shop-api",
    root_is_repo: true,
    repos: [],
    has_other_files: false,
  };
  const pending = inspectFolder(client, "/tmp/shop-api");
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "folder_scan", scan },
  });
  expect(command).toEqual({ type: "inspect_folder", path: "/tmp/shop-api" });
  await expect(pending).resolves.toEqual(scan);
  client.dispose();
});

test("rescanProject and setProjectIsolation send the project id", async () => {
  const { client, socket } = await openedClient();
  expect(await exchange(socket, rescanProject(client, PROJECT_ID), projectOk())).toEqual({
    type: "rescan_project",
    id: PROJECT_ID,
  });
  expect(
    await exchange(
      socket,
      setProjectIsolation(client, PROJECT_ID, "in_place"),
      projectOk({ ...SAMPLE, isolation: "in_place" }),
    ),
  ).toEqual({
    type: "set_project_isolation",
    id: PROJECT_ID,
    isolation: "in_place",
  });
  client.dispose();
});

test("createFirstCommit sends project and repo ids", async () => {
  const { client, socket } = await openedClient();
  const command = await exchange(
    socket,
    createFirstCommit(client, PROJECT_ID, REPO_ID),
    projectOk(),
  );
  expect(command).toEqual({
    type: "create_first_commit",
    id: PROJECT_ID,
    repo: REPO_ID,
  });
  client.dispose();
});

test("updateProject omits unset fields and clears description with null", async () => {
  const { client, socket } = await openedClient();
  const clear = await exchange(
    socket,
    updateProject(client, { id: PROJECT_ID, description: null }),
    projectOk({ ...SAMPLE, description: undefined }),
  );
  expect(clear).toEqual({ type: "update_project", id: PROJECT_ID, description: null });
  const named = await exchange(
    socket,
    updateProject(client, {
      id: PROJECT_ID,
      name: "shop",
      icon: { kind: "monogram" },
    }),
    projectOk({ ...SAMPLE, name: "shop" }),
  );
  expect(named).toEqual({
    type: "update_project",
    id: PROJECT_ID,
    name: "shop",
    icon: { kind: "monogram" },
  });
  client.dispose();
});

test("setProjectIconImage and getProjectIcon round-trip bytes", async () => {
  const { client, socket } = await openedClient();
  expect(
    await exchange(
      socket,
      setProjectIconImage(client, PROJECT_ID, "/tmp/icon.png"),
      projectOk({ ...SAMPLE, icon: { kind: "image", url: "kas-data://projects/x/icon.png" } }),
    ),
  ).toEqual({
    type: "set_project_icon_image",
    id: PROJECT_ID,
    path: "/tmp/icon.png",
  });
  const pending = getProjectIcon(client, PROJECT_ID);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "project_icon", mime: "image/png", data_base64: "abc" },
  });
  expect(command).toEqual({ type: "get_project_icon", id: PROJECT_ID });
  await expect(pending).resolves.toEqual({ mime: "image/png", data_base64: "abc" });
  client.dispose();
});

test("undo and coordinator-edits wrappers send ids", async () => {
  const { client, socket } = await openedClient();
  expect(
    await exchange(socket, undoProjectIdentity(client, PROJECT_ID), projectOk()),
  ).toEqual({ type: "undo_project_identity", id: PROJECT_ID });
  expect(
    await exchange(
      socket,
      setProjectCoordinatorEdits(client, PROJECT_ID, false),
      projectOk({ ...SAMPLE, coordinator_can_edit_identity: false }),
    ),
  ).toEqual({
    type: "set_project_coordinator_edits",
    id: PROJECT_ID,
    enabled: false,
  });
  client.dispose();
});

test("deleteProject sends the project id and expects done", async () => {
  const { client, socket } = await openedClient();
  const pending = deleteProject(client, PROJECT_ID);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "done" },
  });
  expect(command).toEqual({ type: "delete_project", project: PROJECT_ID });
  await expect(pending).resolves.toEqual(undefined);
  client.dispose();
});

test("listProjects surfaces a daemon failure", async () => {
  const { client, socket } = await openedClient();
  const pending = listProjects(client);
  await expectDaemonFailure(socket, pending, "store down");
  client.dispose();
});
