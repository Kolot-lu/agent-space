import { expect, test } from "nsh/test";
import type { Agent } from "../generated";
import { SAMPLE_AGENTS } from "../features/workspace/sample-agents";
import { SAMPLE_LIMIT_CLAUDE_WINDOW } from "../features/workspace/sample-limits";
import { expectDaemonFailure, exchange, openedClient } from "./fake-client";
import { listLimits, resumeAgentNow } from "./limits";

const BACKEND = SAMPLE_AGENTS[2] as Agent;

test("listLimits sends list_limits and returns limits", async () => {
  const { client, socket } = await openedClient();
  const pending = listLimits(client);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "limits", limits: [SAMPLE_LIMIT_CLAUDE_WINDOW] },
  });
  expect(command).toEqual({ type: "list_limits" });
  await expect(pending).resolves.toEqual([SAMPLE_LIMIT_CLAUDE_WINDOW]);
  client.dispose();
});

test("resumeAgentNow sends resume_agent_now with the agent id", async () => {
  const { client, socket } = await openedClient();
  const pending = resumeAgentNow(client, BACKEND.id);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "agent", agent: BACKEND },
  });
  expect(command).toEqual({ type: "resume_agent_now", agent: BACKEND.id });
  await expect(pending).resolves.toEqual(BACKEND);
  client.dispose();
});

test("resumeAgentNow surfaces daemon failure messages", async () => {
  const { client, socket } = await openedClient();
  const pending = resumeAgentNow(client, BACKEND.id);
  await expectDaemonFailure(
    socket,
    pending,
    "session could not be resumed",
    "busy",
  );
  client.dispose();
});
