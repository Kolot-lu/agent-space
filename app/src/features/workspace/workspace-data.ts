import { untracked } from "nsh";
import {
  listAgents,
  listMessages,
  listPendingPermissions,
  listTasks,
  errorMessage,
  type DaemonClient,
} from "../../api";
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
  /** Removed agents of the project, kept only to name them. */
  readonly removed: {
    (): Agent[];
    set: (value: Agent[]) => void;
  };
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

type BoardRead = { readonly project: Project["id"]; readonly done: Promise<void> };

/** The latest task list read of a screen that is still on its way. */
const boardReads = new WeakMap<WorkspaceSignals, BoardRead>();

/** Reads the task list. Only the latest read counts: the screen may show another project by now. */
function readTasks(client: DaemonClient, project: Project, store: WorkspaceSignals): Promise<void> {
  const latest = (): boolean => boardReads.get(store) === read;
  const done = listTasks(client, project.id)
    .then((list) => {
      if (latest()) {
        store.tasks.set(list);
      }
    })
    .finally(() => {
      if (latest()) {
        boardReads.delete(store);
      }
    });
  const read: BoardRead = { project: project.id, done };
  boardReads.set(store, read);
  return done;
}

/**
 * Reloads agents, tasks, messages and pending permissions for the project. A failure shows the
 * error and keeps what was already loaded.
 */
export async function refreshWorkspace(
  client: DaemonClient,
  project: Project,
  store: WorkspaceSignals,
): Promise<void> {
  store.loading.set(true);
  store.error.set(null);
  // Asked for at once: the Feed names tasks on its report cards.
  const board = readTasks(client, project, store);
  board.catch(() => undefined);
  try {
    const all = await listAgents(client, project.id, true);
    const list = sortAgents(all.filter((agent) => agent.removed_at == null));
    store.agents.set(list);
    store.removed.set(all.filter((agent) => agent.removed_at != null));
    const current = untracked(() => store.selection());
    if (current.type === "agent" && !list.some((a) => a.id === current.id)) {
      store.selection.set({ type: "feed" });
    }
    await refreshMessages(client, project, store);
    await refreshPermissions(client, project, store);
    await board;
  } catch (err) {
    // A slow daemon is no reason to empty the sidebar: agents of this project stay.
    const shown = untracked(() => store.agents());
    if (shown != null && !shown.every((agent) => agent.project_id === project.id)) {
      store.agents.set(null);
    }
    store.error.set(errorMessage(err));
  } finally {
    store.loading.set(false);
  }
}

/**
 * Loads tasks once (no-op when already loaded); a read already on its way is waited for.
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
    const coming = boardReads.get(store);
    await (coming?.project === project.id ? coming.done : readTasks(client, project, store));
  } catch (err) {
    store.error.set(errorMessage(err));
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
    store.error.set(errorMessage(err));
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
