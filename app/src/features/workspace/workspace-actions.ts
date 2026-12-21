import {
  answerPermission,
  pauseAgent,
  resumeAgent,
  sendInput,
  sendToCoordinator,
  errorMessage,
  stopAgent,
  type DaemonClient,
} from "../../api";
import type {
  Agent,
  AgentId,
  AttachmentId,
  PermissionMode,
  PermissionRequest,
  Project,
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

async function withBusy(
  flags: WorkspaceBusy,
  fn: () => Promise<void>,
): Promise<void> {
  flags.busy.set(true);
  flags.error.set(null);
  try {
    await fn();
  } catch (err) {
    flags.error.set(errorMessage(err));
    throw err;
  } finally {
    flags.busy.set(false);
  }
}

/** Pause / resume / stop and upsert the agent. */
export async function controlAgent(
  client: DaemonClient,
  flags: WorkspaceBusy,
  agent: Agent,
  kind: "pause" | "resume" | "stop",
): Promise<void> {
  await withBusy(flags, async () => {
    const updated =
      kind === "pause"
        ? await pauseAgent(client, agent.id)
        : kind === "resume"
          ? await resumeAgent(client, agent.id)
          : await stopAgent(client, agent.id);
    upsertAgent(flags.agents, updated);
  });
}

/** Sends prompt text to an agent. */
export async function sendToAgent(
  client: DaemonClient,
  flags: WorkspaceBusy,
  agent: Agent,
  text: string,
  attachments: readonly AttachmentId[] = [],
): Promise<void> {
  await withBusy(flags, async () => {
    await sendInput(client, agent.id, text, attachments);
  });
}

/** Sends text to the coordinator and refreshes the workspace store. */
export async function sendCoordinatorMessage(
  client: DaemonClient,
  project: Project,
  store: WorkspaceSignals,
  flags: WorkspaceBusy,
  text: string,
  permissionMode?: PermissionMode,
  attachments: readonly AttachmentId[] = [],
  coordinatorId?: AgentId,
): Promise<void> {
  await withBusy(flags, async () => {
    if (attachments.length > 0 && coordinatorId != null) {
      await sendInput(client, coordinatorId, text, attachments);
    } else {
      await sendToCoordinator(client, project.id, text, permissionMode);
    }
    await refreshWorkspace(client, project, store);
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
