import { expect, test } from "nsh/test";
import { exchange, openedClient } from "../../api/fake-client";
import type { DaemonClient } from "../../api";
import type { FakeWebSocket } from "../../api/fake-socket";
import { SAMPLE_PROJECTS } from "../projects";
import { createPanicController, type PanicController } from "./controller";

const PROJECT = SAMPLE_PROJECTS[0]!;
const AGENT = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

async function loadPreview(
  socket: FakeWebSocket,
  panic: PanicController,
  output: {
    readonly running_commands: number;
    readonly queued_commands: number;
    readonly agents: string[];
    readonly projects: string[];
  },
): Promise<void> {
  const opened = panic.openDialog();
  await exchange(socket, opened, {
    status: "success",
    output: { type: "panic_preview", ...output },
  });
  await opened;
}

function bindPanic(client: DaemonClient): PanicController {
  return createPanicController({
    getClient: () => client,
    getProjects: () => SAMPLE_PROJECTS,
  });
}

test("openDialog loads preview; confirm calls panic and sets the result", async () => {
  const { client, socket } = await openedClient();
  const panic = bindPanic(client);

  await loadPreview(socket, panic, {
    running_commands: 3,
    queued_commands: 2,
    agents: [AGENT, "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb"],
    projects: [PROJECT.id],
  });
  expect(panic.open()).toBe(true);
  expect(panic.preview()).toEqual({
    runningCommands: 3,
    queuedCommands: 2,
    agentCount: 2,
    projectNames: [PROJECT.name],
  });

  const confirmed = panic.confirm();
  await exchange(socket, confirmed, {
    status: "success",
    output: {
      type: "panic_report",
      killed_commands: 3,
      cancelled_commands: 2,
      paused_agents: [AGENT],
      projects: [PROJECT.id],
      failures: ["backend: pause failed"],
    },
  });
  await confirmed;
  expect(panic.open()).toBe(false);
  expect(panic.result()).toEqual({
    killedCommands: 3,
    cancelledCommands: 2,
    pausedAgents: 1,
    failures: ["backend: pause failed"],
  });

  client.dispose();
});

test("empty preview stays open with nothing to stop", async () => {
  const { client, socket } = await openedClient();
  const panic = bindPanic(client);

  await loadPreview(socket, panic, {
    running_commands: 0,
    queued_commands: 0,
    agents: [],
    projects: [],
  });
  expect(panic.preview()).toEqual({
    runningCommands: 0,
    queuedCommands: 0,
    agentCount: 0,
    projectNames: [],
  });

  client.dispose();
});
