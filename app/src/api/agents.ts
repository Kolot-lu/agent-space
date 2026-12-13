import type {
  Agent,
  AgentEvent,
  AgentId,
  Message,
  PermissionMode,
  PermissionRequest,
  PermissionRequestId,
  ProjectId,
} from "../generated";
import type { DaemonClient } from "./client";
import { DaemonError } from "./errors";

/** Default page size for `tail_events`. */
export const DEFAULT_TAIL_EVENTS_LIMIT = 200;

/** Default page size for `list_messages`. */
export const DEFAULT_LIST_MESSAGES_LIMIT = 200;

/**
 * Lists agents for a project (`list_agents`).
 */
export async function listAgents(
  client: DaemonClient,
  project: ProjectId,
): Promise<Agent[]> {
  const outcome = await client.request({ type: "list_agents", project });
  if (outcome.status === "failure") {
    throw DaemonError.fromApiError(outcome.error);
  }
  if (outcome.output.type !== "agents") {
    throw new DaemonError(
      "internal",
      `unexpected list_agents outcome: ${outcome.output.type}`,
    );
  }
  return outcome.output.agents;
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
 * Sends prompt text to an agent (`send_input`).
 */
export async function sendInput(
  client: DaemonClient,
  agent: AgentId,
  text: string,
): Promise<void> {
  expectDone(await client.request({ type: "send_input", agent, text }), "send_input");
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
  if (outcome.status === "failure") {
    throw DaemonError.fromApiError(outcome.error);
  }
  if (outcome.output.type !== "agent_events") {
    throw new DaemonError(
      "internal",
      `unexpected tail_events outcome: ${outcome.output.type}`,
    );
  }
  return outcome.output.events;
}

/**
 * Lists mailbox messages for a project (`list_messages`).
 */
export async function listMessages(
  client: DaemonClient,
  project: ProjectId,
  limit: number = DEFAULT_LIST_MESSAGES_LIMIT,
): Promise<Message[]> {
  const outcome = await client.request({
    type: "list_messages",
    project,
    limit,
  });
  if (outcome.status === "failure") {
    throw DaemonError.fromApiError(outcome.error);
  }
  if (outcome.output.type !== "messages") {
    throw new DaemonError(
      "internal",
      `unexpected list_messages outcome: ${outcome.output.type}`,
    );
  }
  return outcome.output.messages;
}

/**
 * Sends text to the project's coordinator (`send_to_coordinator`).
 * The daemon may start the coordinator on the first message.
 * Pass `permissionMode` only when starting or overriding the first-message mode.
 */
export async function sendToCoordinator(
  client: DaemonClient,
  project: ProjectId,
  text: string,
  permissionMode?: PermissionMode,
): Promise<void> {
  expectDone(
    await client.request({
      type: "send_to_coordinator",
      project,
      text,
      ...(permissionMode != null ? { permission_mode: permissionMode } : {}),
    }),
    "send_to_coordinator",
  );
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
  if (outcome.status === "failure") {
    throw DaemonError.fromApiError(outcome.error);
  }
  if (outcome.output.type !== "permissions") {
    throw new DaemonError(
      "internal",
      `unexpected list_pending_permissions outcome: ${outcome.output.type}`,
    );
  }
  return outcome.output.requests;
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
  if (outcome.status === "failure") {
    throw DaemonError.fromApiError(outcome.error);
  }
  if (outcome.output.type !== "agent") {
    throw new DaemonError(
      "internal",
      `unexpected ${command} outcome: ${outcome.output.type}`,
    );
  }
  return outcome.output.agent;
}

function expectDone(
  outcome: Awaited<ReturnType<DaemonClient["request"]>>,
  command: string,
): void {
  if (outcome.status === "failure") {
    throw DaemonError.fromApiError(outcome.error);
  }
  if (outcome.output.type !== "done") {
    throw new DaemonError(
      "internal",
      `unexpected ${command} outcome: ${outcome.output.type}`,
    );
  }
}
