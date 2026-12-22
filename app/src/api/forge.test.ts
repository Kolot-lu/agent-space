import { expect, test } from "nsh/test";
import type { Event, ForgeLinkDto, ForgeSettingsDto, ForgeViewDto } from "../generated";
import { SAMPLE_AGENTS } from "../features/workspace/sample-agents";
import { exchange, openedClient, wait } from "./fake-client";
import {
  disconnectForge,
  getForge,
  onForgeChanged,
  prModeNote,
  prModeRepos,
  setForge,
  syncForgeNow,
  verifyForge,
} from "./forge";

const PROJECT = SAMPLE_AGENTS[0]!.project_id;
const SETTINGS: ForgeSettingsDto = {
  repos: [],
  pr_on_approve: true,
  comments_to_fix_tasks: true,
  merge: { require_ci_green: true, delete_branch_after_merge: true },
};
const VIEW: ForgeViewDto = { settings: SETTINGS, repos: [], links: [] };
const LINK: ForgeLinkDto = {
  id: "11111111-1111-4111-8111-111111111401",
  project: PROJECT,
  task: "11111111-1111-4111-8111-111111111101",
  repo: "11111111-1111-4111-8111-111111111301",
  kind: { type: "pull_request", branch: "kas/w/search", head_sha: "abc123" },
  number: 42,
  url: "https://github.com/acme/shop/pull/42",
  state: "open",
  ci: { type: "pending" },
  synced_at: 1,
};

test("getForge and setForge send the matching commands and return the view", async () => {
  const { client, socket } = await openedClient();
  const read = getForge(client, PROJECT);
  expect(
    await exchange(socket, read, {
      status: "success",
      output: { type: "forge", view: VIEW },
    }),
  ).toEqual({ type: "get_forge", project: PROJECT });
  await expect(read).resolves.toEqual(VIEW);
  const write = setForge(client, PROJECT, SETTINGS);
  expect(
    await exchange(socket, write, {
      status: "success",
      output: { type: "forge", view: VIEW },
    }),
  ).toEqual({ type: "set_forge", project: PROJECT, settings: SETTINGS });
  client.dispose();
});

test("verify, disconnect and sync send their commands", async () => {
  const { client, socket } = await openedClient();
  const verify = verifyForge(client, PROJECT);
  expect(
    await exchange(socket, verify, {
      status: "success",
      output: {
        type: "forge_account",
        account: { login: "octo-user", scopes: ["repo"] },
      },
    }),
  ).toEqual({ type: "verify_forge", project: PROJECT });
  await expect(verify).resolves.toEqual({ login: "octo-user", scopes: ["repo"] });
  const off = disconnectForge(client, PROJECT);
  expect(
    await exchange(socket, off, {
      status: "success",
      output: { type: "forge", view: VIEW },
    }),
  ).toEqual({ type: "disconnect_forge", project: PROJECT });
  const sync = syncForgeNow(client, PROJECT);
  expect(
    await exchange(socket, sync, { status: "success", output: { type: "done" } }),
  ).toEqual({ type: "sync_forge_now", project: PROJECT });
  client.dispose();
});

test("a failed reply throws", async () => {
  const { client, socket } = await openedClient();
  const read = getForge(client, PROJECT);
  const assertion = expect(read).rejects.toThrow("no such project");
  await exchange(socket, read.catch(() => undefined), {
    status: "failure",
    error: { code: "not_found", message: "no such project" },
  });
  await assertion;
  client.dispose();
});

test("onForgeChanged forwards forge_changed events only", async () => {
  const { client, socket } = await openedClient();
  const seen: ForgeLinkDto[] = [];
  const stop = onForgeChanged(client, (_project, link) => seen.push(link));
  const event: Event = { type: "forge_changed", project: PROJECT, link: LINK };
  socket.simulateMessage(JSON.stringify({ type: "event", event }));
  socket.simulateMessage(
    JSON.stringify({ type: "event", event: { type: "tasks_changed", project: PROJECT } }),
  );
  await wait(10);
  expect(seen).toEqual([LINK]);
  stop();
  client.dispose();
});

const MAPPED: ForgeViewDto = {
  settings: {
    ...SETTINGS,
    connection: {
      kind: "gitlab",
      api_base: "https://gitlab.example.com/api/v4",
      token: "11111111-1111-4111-8111-111111111501",
    },
  },
  repos: [
    { repo: "r1", repo_name: "backend", slug: "acme/shop-api", mapped_from: "remote" },
    { repo: "r2", repo_name: "docs" },
  ],
  links: [],
};

test("prModeRepos names the host for mapped repositories only", () => {
  expect([...prModeRepos(MAPPED)]).toEqual([["r1", "GitLab"]]);
  expect(prModeNote("GitLab")).toBe("PR mode: merge checks run on GitLab");
});

test("prModeRepos is empty when disconnected or pull requests are off", () => {
  expect(prModeRepos(VIEW).size).toBe(0);
  const off = { ...MAPPED, settings: { ...MAPPED.settings, pr_on_approve: false } };
  expect(prModeRepos(off).size).toBe(0);
});
