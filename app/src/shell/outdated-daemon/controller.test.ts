import { expect, test } from "nsh/test";
import type { DaemonClient } from "../../api";
import type { Agent, Event, Project } from "../../generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../../features/workspace";
import { createOutdatedDaemonController, type OutdatedDaemonController } from "./controller";
import { BUSY_SAMPLE_AGENT_IDS, manualScheduler } from "./fake-scheduler";

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function fakeClient(): {
  client: DaemonClient;
  emit: (event: Event) => void;
} {
  const listeners: Array<(event: Event) => void> = [];
  const client = {
    subscribe: (listener: (event: Event) => void) => {
      listeners.push(listener);
      return () => {
        const index = listeners.indexOf(listener);
        if (index >= 0) {
          listeners.splice(index, 1);
        }
      };
    },
  } as unknown as DaemonClient;
  return {
    client,
    emit: (event) => {
      for (const listener of listeners) {
        listener(event);
      }
    },
  };
}

function idleAgent(agent: Agent): Agent {
  return { ...agent, status: { type: "idle" } };
}

test("outdated_busy shows the banner waiting state", () => {
  const controller = createOutdatedDaemonController({
    reconnect: async () => {},
    getClient: () => null,
  });
  controller.applyEnsureResult({ kind: "outdated_busy" });
  expect(controller.showsBanner()).toBe(true);
  expect(controller.phase()).toEqual({ kind: "outdated_waiting" });
  controller.dispose();
});

const NO_STOP_APIS = {
  listProjects: async () => [] as Project[],
  listAgents: async () => [] as Agent[],
  stopAgent: async (_c: DaemonClient, id: string): Promise<Agent> => {
    throw new Error(`unexpected stop ${id}`);
  },
};

/** Outdated controller bound to a fake client, with a manual idle timer. */
function waitingController(onReconnect: (c: OutdatedDaemonController) => void) {
  const scheduler = manualScheduler();
  const { client, emit } = fakeClient();
  let reconnects = 0;
  const controller: OutdatedDaemonController = createOutdatedDaemonController({
    reconnect: async () => {
      reconnects += 1;
      onReconnect(controller);
    },
    getClient: () => client,
    apis: NO_STOP_APIS,
    schedule: scheduler.schedule,
  });
  controller.applyEnsureResult({ kind: "outdated_busy" });
  controller.bindClient(client);
  emit({ type: "agent_saved", agent: idleAgent(SAMPLE_AGENTS[1]!) });
  return { controller, scheduler, emit, reconnects: () => reconnects };
}

test("all agents idle after debounce restarts once via reconnect", async () => {
  const { controller, scheduler, reconnects } = waitingController((c) =>
    c.applyEnsureResult({ kind: "restarted", pid: 1 }),
  );
  expect(scheduler.isPending()).toBe(true);
  scheduler.fire();
  await wait(0);
  expect(reconnects()).toBe(1);
  expect(controller.showsBanner()).toBe(false);
  controller.dispose();
});

test("an agent going busy within the debounce cancels auto-restart", () => {
  const { controller, scheduler, emit, reconnects } = waitingController(() => {});
  expect(scheduler.isPending()).toBe(true);
  emit({ type: "agent_saved", agent: SAMPLE_AGENTS[1]! });
  expect(scheduler.isPending()).toBe(false);
  expect(reconnects()).toBe(0);
  controller.dispose();
});

test("Restart now stops busy agents then reconnects with a forced stop; failure keeps the banner", async () => {
  const stopped: string[] = [];
  const reconnects: unknown[] = [];
  const { client } = fakeClient();
  const controller = createOutdatedDaemonController({
    reconnect: async (connect) => {
      reconnects.push(connect);
      controller.applyConnectFailed("spawn failed");
    },
    getClient: () => client,
    apis: {
      listProjects: async () => [SAMPLE_WORKSPACE_PROJECT] as Project[],
      listAgents: async () => SAMPLE_AGENTS as Agent[],
      stopAgent: async (_c, id) => {
        stopped.push(id);
        const agent = SAMPLE_AGENTS.find((a) => a.id === id)!;
        return { ...agent, status: { type: "stopped" } };
      },
    },
  });
  controller.applyEnsureResult({ kind: "outdated_busy" });
  controller.bindClient(client);
  await wait(0);
  controller.confirmRestartNow();
  await wait(0);
  await wait(0);
  expect(stopped.sort()).toEqual([...BUSY_SAMPLE_AGENT_IDS]);
  expect(reconnects).toEqual([{ forceShutdown: true }]);
  expect(controller.phase().kind).toBe("failed");
  expect(controller.errorMessage()).toBe("spawn failed");
  expect(controller.showsBanner()).toBe(true);
  controller.dispose();
});
