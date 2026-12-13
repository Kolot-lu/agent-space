import { expect, test } from "nsh/test";
import type { NewAgent } from "../generated";
import { SAMPLE_AGENTS } from "../features/workspace/sample-agents";
import { spawnAgent } from "./agents";
import { exchange, openedClient } from "./fake-client";

const PROJECT = SAMPLE_AGENTS[0]!.project_id;
const CREATED = SAMPLE_AGENTS[2]!;

test("spawnAgent sends spawn_agent with project and NewAgent", async () => {
  const { client, socket } = await openedClient();
  const agent: NewAgent = {
    name: "qa",
    role: "backend",
    kind: "worker",
    model: { provider: "claude", model: "sonnet" },
    permission_mode: "manual",
  };
  const pending = spawnAgent(client, PROJECT, agent);
  const command = await exchange(socket, pending, {
    status: "success",
    output: { type: "agent", agent: CREATED },
  });
  expect(command).toEqual({ type: "spawn_agent", project: PROJECT, agent });
  await expect(pending).resolves.toEqual(CREATED);
  client.dispose();
});
