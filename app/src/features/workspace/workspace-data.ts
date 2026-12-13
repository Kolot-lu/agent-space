import { untracked } from "nsh";
import {
  listAgents,
  listMessages,
  listPendingPermissions,
  listTasks,
  type DaemonClient,
} from "../../api";
import { DaemonError } from "../../api/errors";
import type {
  Agent,
  AgentId,
  Message,
  Project,
  Task,
} from "../../generated";
import type { PendingPermissionsStore } from "../permissions";
import type { WorkspaceSelection } from "./agents-sidebar";
import { sortAgents } from "./sort-agents";
import { unreadCountsByAgent } from "./unread";

export type WorkspaceSignals = {
  readonly agents: {
    (): Agent[] | null;
    set: (value: Agent[] | null) => void;
  };
  readonly tasks: {
    (): Task[] | null;
    set: (value: Task[] | null) => void;
  };
  readonly messages: {
    (): Message[] | null;
    set: (value: Message[] | null) => void;
  };
  readonly selection: {
    (): WorkspaceSelection;
    set: (value: WorkspaceSelection) => void;
  };
  readonly loading: {
    (): boolean;
    set: (value: boolean) => void;
  };
  readonly tasksLoading: {
    (): boolean;
    set: (value: boolean) => void;
  };
  readonly messagesLoading: {
    (): boolean;
    set: (value: boolean) => void;
  };
  readonly error: {
    (): string | null;
    set: (value: string | null) => void;
  };
  readonly unreadByAgent: {
    (): Map<AgentId, number>;
    set: (value: Map<AgentId, number>) => void;
  };
  readonly pendingStore: PendingPermissionsStore;
};

/**
 * Syncs per-agent unread counts from the messages store.
 */
export function syncUnreadFromMessages(store: WorkspaceSignals): void {
  const list = store.messages();
  store.unreadByAgent.set(
    list != null ? unreadCountsByAgent(list) : new Map(),
  );
}

/**
 * Reloads agents, messages and pending permissions for the project.
 */
export async function refreshWorkspace(
  client: DaemonClient,
  project: Project,
  store: WorkspaceSignals,
): Promise<void> {
  store.loading.set(true);
  store.error.set(null);
  try {
    const list = sortAgents(await listAgents(client, project.id));
    store.agents.set(list);
    const current = untracked(() => store.selection());
    if (current.type === "agent" && !list.some((a) => a.id === current.id)) {
      store.selection.set({ type: "feed" });
    }
    await refreshMessages(client, project, store);
    await refreshPermissions(client, project, store);
    if (untracked(() => store.tasks()) != null) {
      store.tasks.set(await listTasks(client, project.id));
    }
  } catch (err) {
    store.agents.set(null);
    store.error.set(formatError(err));
  } finally {
    store.loading.set(false);
  }
}

/**
 * Loads tasks once (no-op when already loaded).
 */
export async function ensureTasksLoaded(
  client: DaemonClient,
  project: Project,
  store: WorkspaceSignals,
): Promise<void> {
  if (untracked(() => store.tasks()) != null) {
    return;
  }
  store.tasksLoading.set(true);
  store.error.set(null);
  try {
    store.tasks.set(await listTasks(client, project.id));
  } catch (err) {
    store.error.set(formatError(err));
  } finally {
    store.tasksLoading.set(false);
  }
}

/**
 * Loads messages once when the store is still empty.
 */
export async function ensureMessagesLoaded(
  client: DaemonClient,
  project: Project,
  store: WorkspaceSignals,
): Promise<void> {
  if (untracked(() => store.messages()) != null) {
    return;
  }
  try {
    await refreshMessages(client, project, store);
  } catch (err) {
    store.error.set(formatError(err));
  }
}

/**
 * Reloads pending permissions only.
 */
export async function refreshPermissions(
  client: DaemonClient,
  project: Project,
  store: WorkspaceSignals,
): Promise<void> {
  const list = await listPendingPermissions(client, project.id);
  store.pendingStore.setAll(list);
}

async function refreshMessages(
  client: DaemonClient,
  project: Project,
  store: WorkspaceSignals,
): Promise<void> {
  store.messagesLoading.set(true);
  try {
    store.messages.set(await listMessages(client, project.id));
    syncUnreadFromMessages(store);
  } finally {
    store.messagesLoading.set(false);
  }
}

/** Formats API / unknown errors for workspace banners. */
export function formatError(err: unknown): string {
  if (err instanceof DaemonError) {
    return err.message;
  }
  if (err instanceof Error) {
    return err.message;
  }
  return String(err);
}
