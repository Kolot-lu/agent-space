import { signal } from "nsh";
import { expect, test } from "nsh/test";
import { createDaemonClient, probeWebSocket, type ConnStatus, type DaemonClient } from "../../api";
import type { DoctorReport } from "../../generated";
import { ensureCurrentBuild } from "../../api/daemon-restart";
import { FakeWebSocket } from "../../api/fake-socket";
import { connectDaemon } from "../session-connect";
import { createOutdatedDaemonController } from "./controller";
import { manualScheduler } from "./fake-scheduler";
import { defaultRestartFlowApis } from "./restart-flow";

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/**
 * A daemon of an older build: it says hello, refuses a plain shutdown while it has work and,
 * like the real one, silently ignores every request it does not know.
 */
function oldDaemon(buildId: string) {
  const state = { work: 1, answersWork: true, answersHello: true, shutdowns: 0 };
  const createSocket = (): WebSocket => {
    const socket = new FakeWebSocket();
    const reply = (value: unknown): void => {
      void Promise.resolve().then(() => socket.simulateMessage(JSON.stringify(value)));
    };
    const respond = (id: number, outcome: unknown): void =>
      reply({ type: "response", id, outcome });
    const send = socket.send.bind(socket);
    socket.send = (data: string) => {
      send(data);
      const message = JSON.parse(data);
      if (message.type === "hello") {
        if (!state.answersHello) {
          return;
        }
        reply({ type: "welcome", protocol_version: 1, daemon_version: "0.1.0", build_id: buildId });
      } else if (message.command.type === "shutdown") {
        state.shutdowns += 1;
        respond(message.id, {
          status: "failure",
          error: { code: "busy", message: "work is pending" },
        });
      } else if (message.command.type === "get_pending_work" && state.answersWork) {
        respond(message.id, {
          status: "success",
          output: {
            type: "pending_work",
            work: {
              working_agents: 0,
              queued_starts: 0,
              waiting_for_limit: 0,
              commands: state.work,
              merges: 0,
              updating: false,
            },
          },
        });
      }
    };
    return socket as unknown as WebSocket;
  };
  return { state, createSocket };
}

/** The real connect path and controller against {@link oldDaemon}. */
function app(buildId: string) {
  const daemon = oldDaemon(buildId);
  const scheduler = manualScheduler();
  const delays: number[] = [];
  const client = signal<DaemonClient | null>(null);
  let clients = 0;
  const apis = defaultRestartFlowApis();
  const controller = createOutdatedDaemonController({
    reconnect: () => connect(),
    getClient: () => client(),
    apis: {
      ...apis,
      listProjects: async () => [],
      isReachable: (c) => probeWebSocket(c.url, daemon.createSocket),
    },
    schedule: (run, ms) => {
      delays.push(ms);
      return scheduler.schedule(run, ms);
    },
  });
  function connect(): Promise<void> {
    return connectDaemon({
      report: signal<DoctorReport | null>(null),
      doctorError: signal<string | null>(null),
      doctorLoading: signal(false),
      status: signal<ConnStatus>("idle"),
      detail: signal(""),
      projectsError: signal<string | null>(null),
      projectsLoading: signal(false),
      clientRef: client,
      loadToken: async () => "t",
      ensure: (options) =>
        ensureCurrentBuild(
          "ws://fake/ui",
          "kas",
          {
            ...options,
            createSocket: daemon.createSocket,
            run: async () => ({ code: 0, stdout: "kas 0.1.0 (new+2:2)\n", stderr: "" }),
          },
          async () => {
            throw new Error("should not spawn");
          },
        ),
      createClient: (options) => {
        clients += 1;
        return createDaemonClient({
          ...options,
          url: "ws://fake/ui",
          createSocket: daemon.createSocket,
          requestTimeoutMs: 20,
        });
      },
      onEnsureResult: (result) => controller.applyEnsureResult(result),
      onClientReady: (ready) => controller.bindClient(ready),
    });
  }
  /** Fires the pending automatic check and lets it finish, request timeouts included. */
  async function check(): Promise<void> {
    scheduler.fire();
    await wait(60);
  }
  return { daemon, controller, client, connect, check, delays, clients: () => clients };
}

test("an old daemon that does not answer the work check keeps one connection and backs off", async () => {
  const run = app("old+1:1");
  run.daemon.state.answersWork = false;
  await run.connect();
  await wait(20);
  const first = run.client();
  for (let i = 0; i < 3; i += 1) {
    await run.check();
  }
  expect(run.clients()).toBe(1);
  expect(run.client()).toBe(first);
  expect(run.daemon.state.shutdowns).toBe(1);
  expect(run.delays.slice(-3)).toEqual([4_000, 8_000, 16_000]);
  expect(run.controller.showsBanner()).toBe(true);
  run.controller.dispose();
  run.client()?.dispose();
});

test("a refused restart keeps the connection, backs off and warns once", async () => {
  const warnings: unknown[] = [];
  const warn = console.warn;
  console.warn = (message: unknown) => {
    warnings.push(message);
  };
  const run = app("old+3:3");
  try {
    await run.connect();
    await wait(20);
    await run.check();
    expect(run.daemon.state.shutdowns).toBe(1);
    // The work check says free, but the daemon still refuses the shutdown.
    run.daemon.state.work = 0;
    await run.check();
    await run.check();
  } finally {
    console.warn = warn;
  }
  expect(run.daemon.state.shutdowns).toBe(3);
  expect(run.clients()).toBe(1);
  expect(run.delays.slice(-2)).toEqual([4_000, 8_000]);
  expect(run.controller.showsBanner()).toBe(true);
  expect(warnings).toHaveLength(1);
  run.controller.dispose();
  run.client()?.dispose();
});

test("a daemon too slow to say hello is not stopped and the open connection stays", async () => {
  const run = app("new+2:2");
  await run.connect();
  await wait(20);
  const first = run.client();
  expect(first?.status).toBe("open");
  run.daemon.state.answersHello = false;
  await run.connect();
  expect(run.daemon.state.shutdowns).toBe(0);
  expect(run.clients()).toBe(1);
  expect(run.client()).toBe(first);
  expect(run.controller.showsBanner()).toBe(false);
  run.controller.dispose();
  first?.dispose();
});
