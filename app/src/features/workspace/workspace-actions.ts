import {
  answerPermission,
  pauseAgent,
  resumeAgent,
  runSessionCommand,
  sendInput,
  sendToCoordinator,
  errorMessage,
  stopAgent,
  type DaemonClient,
  type SessionAgentCommand,
} from "../../api";
import type {
  Agent,
  AgentId,
  AttachmentId,
  PermissionMode,
  PermissionRequest,
  Project,
  PromptDelivery,
} from "../../generated";
import { refreshWorkspace, type WorkspaceSignals } from "./workspace-data";
import { upsertAgent } from "./workspace-events";

export type WorkspaceBusy = {
  readonly busy: { (): boolean; set: (value: boolean) => void };
  readonly error: { (): string | null; set: (value: string | null) => void };
  readonly answeringId: {
    (): string | null;
    set: (value: string | null) => void;
  };
  readonly answerError: {
    (): string | null;
    set: (value: string | null) => void;
  };
  readonly agents: {
    (): Agent[] | null;
    set: (value: Agent[] | null) => void;
  };
};

async function withBusy<T>(
  flags: WorkspaceBusy,
  fn: () => Promise<T>,
): Promise<T> {
  flags.busy.set(true);
  flags.error.set(null);
  try {
    return await fn();
  } catch (err) {
    flags.error.set(errorMessage(err));
    throw err;
  } finally {
    flags.busy.set(false);
  }
}

/** Pause / resume / stop / sleep / wake / start-now and upsert the agent. */
export async function controlAgent(
  client: DaemonClient,
  flags: WorkspaceBusy,
  agent: Agent,
  kind: "pause" | "resume" | "stop" | SessionAgentCommand,
): Promise<void> {
  await withBusy(flags, async () => {
    const updated =
      kind === "pause"
        ? await pauseAgent(client, agent.id)
        : kind === "resume"
          ? await resumeAgent(client, agent.id)
          : kind === "stop"
            ? await stopAgent(client, agent.id)
            : await runSessionCommand(client, kind, agent.id);
    upsertAgent(flags.agents, updated);
  });
}

/** Sends prompt text to an agent; resolves with sent, steered or queued. */
export async function sendToAgent(
  client: DaemonClient,
  flags: WorkspaceBusy,
  agent: Agent,
  text: string,
  attachments: readonly AttachmentId[] = [],
): Promise<PromptDelivery> {
  return withBusy(flags, () => sendInput(client, agent.id, text, attachments));
}

/** Sends text to the coordinator, refreshes the workspace store, and says what happened. */
export async function sendCoordinatorMessage(
  client: DaemonClient,
  project: Project,
  store: WorkspaceSignals,
  flags: WorkspaceBusy,
  text: string,
  permissionMode?: PermissionMode,
  attachments: readonly AttachmentId[] = [],
  coordinatorId?: AgentId,
): Promise<PromptDelivery> {
  return withBusy(flags, async () => {
    const delivery =
      attachments.length > 0 && coordinatorId != null
        ? await sendInput(client, coordinatorId, text, attachments)
        : await sendToCoordinator(client, project.id, text, permissionMode);
    await refreshWorkspace(client, project, store);
    return delivery;
  });
}

/** Answers a permission request. */
export async function answerPermissionRequest(
  client: DaemonClient,
  flags: WorkspaceBusy,
  request: PermissionRequest,
  optionId: string,
): Promise<void> {
  flags.answeringId.set(request.id);
  flags.answerError.set(null);
  try {
    await answerPermission(client, request.id, optionId);
  } catch (err) {
    flags.answerError.set(errorMessage(err));
    throw err;
  } finally {
    flags.answeringId.set(null);
  }
}
