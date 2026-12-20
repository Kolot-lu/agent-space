import { expect, test } from "nsh/test";
import type { Command, Outcome, TaskContextView } from "../generated";
import type { DaemonClient } from "./client";
import { exchange, openedClient } from "./fake-client";
import type { FakeWebSocket } from "./fake-socket";
import { SAMPLE_PROJECT_ID } from "./sample-project";
import { getTaskContext } from "./task-context";

const TASK_ID = "11111111-1111-4111-8111-111111111101";
const AGENT_ID = "22222222-2222-4222-8222-222222222222";

const SNAPSHOT: TaskContextView = {
  kind: "at_start",
  agent_id: AGENT_ID,
  delivered_at: 0,
  budget: 4000,
  tokens: 1,
  sections: [
    {
      kind: "task",
      tokens: 1,
      dropped: 0,
      items: [
        {
          text: "Ship it",
          tokens: 1,
          source: { type: "task", id: TASK_ID },
        },
      ],
    },
  ],
  notes: [],
};

interface ContextCall {
  readonly client: DaemonClient;
  readonly socket: FakeWebSocket;
  readonly pending: Promise<TaskContextView | null>;
}

async function startCall(live: boolean): Promise<ContextCall> {
  const opened = await openedClient();
  const pending = getTaskContext(opened.client, {
    projectId: SAMPLE_PROJECT_ID,
    taskId: TASK_ID,
    live,
  });
  return { client: opened.client, socket: opened.socket, pending };
}

async function reply(
  call: ContextCall,
  outcome: Outcome,
): Promise<Command> {
  return exchange(call.socket, call.pending, outcome);
}

test("get_task_context sends the protocol payload and returns the snapshot", async () => {
  const call = await startCall(false);
  const command = await reply(call, {
    status: "success",
    output: { type: "task_context", context: SNAPSHOT },
  });
  expect(command).toEqual({
    type: "get_task_context",
    project_id: SAMPLE_PROJECT_ID,
    task_id: TASK_ID,
    live: false,
  });
  expect(await call.pending).toEqual(SNAPSHOT);
});

test("get_task_context live rebuild returns a live pack", async () => {
  const live: TaskContextView = {
    ...SNAPSHOT,
    kind: "live",
    agent_id: null,
    delivered_at: null,
  };
  const call = await startCall(true);
  await reply(call, {
    status: "success",
    output: { type: "task_context", context: live },
  });
  expect(await call.pending).toEqual(live);
});

test("get_task_context without a snapshot returns null", async () => {
  const call = await startCall(false);
  await reply(call, {
    status: "success",
    output: { type: "task_context", context: null },
  });
  expect(await call.pending).toBeNull();
});
