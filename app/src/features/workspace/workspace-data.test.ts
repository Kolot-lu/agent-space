import { signal } from "nsh";
import { expect, test } from "nsh/test";
import type { DaemonClient } from "../../api";
import type { Agent, Command, Message, Task } from "../../generated";
import { createPendingPermissionsStore } from "../permissions";
import type { WorkspaceSelection } from "./agents-sidebar";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "./sample-agents";
import { ensureTasksLoaded, refreshWorkspace, type WorkspaceSignals } from "./workspace-data";

const PROJECT = SAMPLE_WORKSPACE_PROJECT;
const AGENTS = SAMPLE_AGENTS.map((agent) => ({ ...agent, project_id: PROJECT.id }));

/** A client whose `list_agents` fails once `state.fail` is set. */
function daemon() {
  const state = { fail: false };
  const client = {
    request: async (command: Command) => {
      if (command.type === "list_agents") {
        return state.fail
          ? { status: "failure", error: { code: "internal", message: "too slow" } }
          : { status: "success", output: { type: "agents", agents: AGENTS } };
      }
      return command.type === "list_messages"
        ? { status: "success", output: { type: "messages", messages: [] } }
        : { status: "success", output: { type: "permissions", requests: [] } };
    },
  } as unknown as DaemonClient;
  return { client, state };
}

function workspaceStore(): WorkspaceSignals {
  const pending = signal<never[]>([]);
  return {
    agents: signal<Agent[] | null>(null),
    tasks: signal<Task[] | null>(null),
    messages: signal<Message[] | null>(null),
    selection: signal<WorkspaceSelection>({ type: "feed" }),
    loading: signal(false),
    tasksLoading: signal(false),
    messagesLoading: signal(false),
    error: signal<string | null>(null),
    unreadByAgent: signal(new Map()),
    pendingStore: createPendingPermissionsStore(
      () => pending(),
      (next) => pending.set(next as never[]),
    ),
    removed: signal<Agent[]>([]),
  };
}

test("a failed refresh keeps the agents already loaded and shows the error", async () => {
  const { client, state } = daemon();
  const store = workspaceStore();
  await refreshWorkspace(client, PROJECT, store);
  state.fail = true;
  await refreshWorkspace(client, PROJECT, store);
  expect(store.agents()).toHaveLength(AGENTS.length);
  expect(store.error()).toContain("too slow");
  expect(store.loading()).toBe(false);
});

test("a failed first load, or one for another project, shows no agents", async () => {
  const { client, state } = daemon();
  const store = workspaceStore();
  state.fail = true;
  await refreshWorkspace(client, PROJECT, store);
  expect(store.agents()).toBe(null);
  state.fail = false;
  await refreshWorkspace(client, PROJECT, store);
  state.fail = true;
  await refreshWorkspace(client, { ...PROJECT, id: "another-project" }, store);
  expect(store.agents()).toBe(null);
});

/** A client that answers `list_tasks` only when told to, in any order. */
function slowBoard() {
  const answers: ((titles: readonly string[]) => void)[] = [];
  const client = {
    request: (command: Command) =>
      command.type === "list_tasks"
        ? new Promise((resolve) => {
            answers.push((titles) => {
              const tasks = titles.map((title) => ({ id: title, title }));
              resolve({ status: "success", output: { type: "tasks", tasks } });
            });
          })
        : daemon().client.request(command),
  } as unknown as DaemonClient;
  return { client, answers };
}

const titles = (store: WorkspaceSignals): string[] | undefined =>
  store.tasks()?.map((task) => task.title);

test("a late task list of the project left behind does not replace the current one", async () => {
  const { client, answers } = slowBoard();
  const store = workspaceStore();
  const left = refreshWorkspace(client, PROJECT, store);
  const current = refreshWorkspace(client, { ...PROJECT, id: "another-project" }, store);
  answers[1]!(["current"]);
  await current;
  answers[0]!(["left behind"]);
  await left;
  expect(titles(store)).toEqual(["current"]);
});

test("opening Tasks waits for the list already asked for; another screen asks for its own", async () => {
  const { client, answers } = slowBoard();
  const [first, second] = [workspaceStore(), workspaceStore()];
  const reads = [
    refreshWorkspace(client, PROJECT, first),
    ensureTasksLoaded(client, PROJECT, first),
    refreshWorkspace(client, PROJECT, second),
  ];
  expect(answers).toHaveLength(2);
  answers.forEach((answer) => answer(["task"]));
  await Promise.all(reads);
  expect([titles(first), titles(second)]).toEqual([["task"], ["task"]]);
});
