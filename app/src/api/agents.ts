import type {
  Agent,
  AgentEvent,
  AgentId,
  AgentRemoval,
  AttachmentId,
  NewAgent,
  PermissionMode,
  PromptDelivery,
  PermissionRequest,
  PermissionRequestId,
  ProjectId,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/** Default page size for `tail_events`. */
export const DEFAULT_TAIL_EVENTS_LIMIT = 200;

/**
 * Spawns an agent in a project (`spawn_agent`).
 */
export async function spawnAgent(
  client: DaemonClient,
  project: ProjectId,
  agent: NewAgent,
): Promise<Agent> {
  return expectAgent(
    await client.request({ type: "spawn_agent", project, agent }),
    "spawn_agent",
  );
}

/**
 * Lists agents for a project (`list_agents`).
 */
export async function listAgents(
  client: DaemonClient,
  project: ProjectId,
  /** Removed agents too: for naming past ones, never for listing agents. */
  includeRemoved = false,
): Promise<Agent[]> {
  const outcome = await client.request({
    type: "list_agents",
    project,
    ...(includeRemoved ? { include_removed: true } : {}),
  });
  return expectOutput(outcome, "agents", "list_agents").agents;
}

/**
 * Pauses a live agent turn (`pause_agent`).
 */
export async function pauseAgent(
  client: DaemonClient,
  agent: AgentId,
): Promise<Agent> {
  return expectAgent(await client.request({ type: "pause_agent", agent }), "pause_agent");
}

/**
 * Resumes a paused agent (`resume_agent`).
 */
export async function resumeAgent(
  client: DaemonClient,
  agent: AgentId,
): Promise<Agent> {
  return expectAgent(await client.request({ type: "resume_agent", agent }), "resume_agent");
}

/**
 * Stops an agent and closes its session (`stop_agent`).
 */
export async function stopAgent(
  client: DaemonClient,
  agent: AgentId,
): Promise<Agent> {
  return expectAgent(await client.request({ type: "stop_agent", agent }), "stop_agent");
}

/**
 * Sends prompt text to an agent (`send_input`), with optional attachment ids.
 * Resolves to whether the prompt was sent or queued for a session slot.
 */
export async function sendInput(
  client: DaemonClient,
  agent: AgentId,
  text: string,
  attachments: readonly AttachmentId[] = [],
): Promise<PromptDelivery> {
  return expectOutput(
    await client.request({
      type: "send_input",
      agent,
      text,
      attachments: [...attachments],
    }),
    "prompt_delivery",
    "send_input",
  ).delivery;
}

/**
 * Reads an agent's timeline after `after_seq` (`tail_events`).
 */
export async function tailEvents(
  client: DaemonClient,
  agent: AgentId,
  afterSeq: number = 0,
  limit: number = DEFAULT_TAIL_EVENTS_LIMIT,
): Promise<AgentEvent[]> {
  const outcome = await client.request({
    type: "tail_events",
    agent,
    after_seq: afterSeq,
    limit,
  });
  return expectOutput(outcome, "agent_events", "tail_events").events;
}

/**
 * Loads the full agent timeline by paging `tail_events` until a page is empty (oldest first,
 * newest last). A short page is no end: the daemon also cuts pages by size.
 */
export async function tailAllEvents(
  client: DaemonClient,
  agent: AgentId,
  limit: number = DEFAULT_TAIL_EVENTS_LIMIT,
): Promise<AgentEvent[]> {
  const all: AgentEvent[] = [];
  let afterSeq = 0;
  for (;;) {
    const page = await tailEvents(client, agent, afterSeq, limit);
    const last = page[page.length - 1];
    // A page that brings nothing newer would repeat forever.
    if (last == null || last.seq <= afterSeq) {
      return all;
    }
    all.push(...page);
    afterSeq = last.seq;
  }
}

/**
 * Sends text to the project's coordinator (`send_to_coordinator`).
 * The daemon may start the coordinator on the first message.
 * Pass `permissionMode` only when starting or overriding the first-message mode.
 * Resolves with what happened: sent, steered into the running turn, or queued.
 */
export async function sendToCoordinator(
  client: DaemonClient,
  project: ProjectId,
  text: string,
  permissionMode?: PermissionMode,
): Promise<PromptDelivery> {
  return expectOutput(
    await client.request({
      type: "send_to_coordinator",
      project,
      text,
      ...(permissionMode != null ? { permission_mode: permissionMode } : {}),
    }),
    "prompt_delivery",
    "send_to_coordinator",
  ).delivery;
}

/**
 * Sets an agent's permission mode (`set_permission_mode`).
 */
export async function setPermissionMode(
  client: DaemonClient,
  agent: AgentId,
  mode: PermissionMode,
): Promise<Agent> {
  return expectAgent(
    await client.request({ type: "set_permission_mode", agent, mode }),
    "set_permission_mode",
  );
}

/**
 * Switches an agent's model and reasoning effort, live when it runs (`set_agent_model`).
 * An omitted effort means the provider's default.
 */
export async function setAgentModel(
  client: DaemonClient,
  agent: AgentId,
  model: string,
  reasoningEffort?: string,
): Promise<Agent> {
  return expectAgent(
    await client.request({
      type: "set_agent_model",
      agent,
      model,
      ...(reasoningEffort != null && reasoningEffort !== ""
        ? { reasoning_effort: reasoningEffort }
        : {}),
    }),
    "set_agent_model",
  );
}

/**
 * Lists pending permission requests for a project (`list_pending_permissions`).
 */
export async function listPendingPermissions(
  client: DaemonClient,
  project: ProjectId,
): Promise<PermissionRequest[]> {
  const outcome = await client.request({
    type: "list_pending_permissions",
    project,
  });
  return expectOutput(outcome, "permissions", "list_pending_permissions").requests;
}

/**
 * Answers a permission request with an option id (`answer_permission`).
 */
export async function answerPermission(
  client: DaemonClient,
  request: PermissionRequestId,
  optionId: string,
): Promise<void> {
  expectDone(
    await client.request({
      type: "answer_permission",
      request,
      option_id: optionId,
    }),
    "answer_permission",
  );
}

function expectAgent(
  outcome: Awaited<ReturnType<DaemonClient["request"]>>,
  command: string,
): Agent {
  return expectOutput(outcome, "agent", command).agent;
}

function expectDone(
  outcome: Awaited<ReturnType<DaemonClient["request"]>>,
  command: string,
): void {
  expectOutput(outcome, "done", command);
}

/**
 * Removes an agent from its project (`remove_agent`). Without `confirm` nothing changes when
 * it has unsaved work or running commands; the result lists them.
 */
export async function removeAgent(
  client: DaemonClient,
  agent: AgentId,
  confirm: boolean,
): Promise<AgentRemoval> {
  const outcome = await client.request({
    type: "remove_agent",
    agent,
    ...(confirm ? { confirm } : {}),
  });
  return expectOutput(outcome, "agent_removal", "remove_agent").removal;
}
