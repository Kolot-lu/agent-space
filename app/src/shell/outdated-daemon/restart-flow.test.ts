import { expect, test } from "nsh/test";
import type { DaemonClient } from "../../api";
import type { Agent, Project } from "../../generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../../features/workspace";
import { listAllAgents, stopBusyAgents } from "./restart-flow";

const IDLE: Agent = {
  ...SAMPLE_AGENTS[3]!,
  id: "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
  name: "idle-worker",
  status: { type: "idle" },
};

const PROJECTS: Project[] = [SAMPLE_WORKSPACE_PROJECT];
const APIS = {
  listProjects: async () => PROJECTS,
  listAgents: async () => [...SAMPLE_AGENTS, IDLE],
};

test("listAllAgents returns every agent across projects", async () => {
  const all = await listAllAgents({} as DaemonClient, APIS);
  expect(all).toHaveLength(SAMPLE_AGENTS.length + 1);
});

test("stopBusyAgents stops only shutdown-blocking statuses", async () => {
  const stopped: string[] = [];
  await stopBusyAgents({} as DaemonClient, {
    ...APIS,
    stopAgent: async (_client, id) => {
      stopped.push(id);
      const agent =
        SAMPLE_AGENTS.find((a) => a.id === id) ??
        IDLE;
      return { ...agent, status: { type: "stopped" } };
    },
  });
  expect(stopped.sort()).toEqual(
    [
      SAMPLE_AGENTS[0]!.id,
      SAMPLE_AGENTS[1]!.id,
      SAMPLE_AGENTS[2]!.id,
    ].sort(),
  );
  expect(stopped).not.toContain(SAMPLE_AGENTS[3]!.id);
  expect(stopped).not.toContain(IDLE.id);
});
