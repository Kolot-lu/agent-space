import type { Agent, Event, Message, Project, Task } from "../../generated";
import { upsertMessage } from "../messages";
import type { PendingPermissionsStore } from "../permissions";
import { upsertTask } from "../tasks";
import type { WorkspaceSelection } from "./agents-sidebar";
import { sortAgents } from "./sort-agents";

type SignalBox<T> = {
  (): T;
  set: (value: T) => void;
};

/**
 * Applies a daemon push event to workspace agent / selection / pending / board state.
 */
export function applyWorkspaceEvent(
  event: Event,
  agents: SignalBox<Agent[] | null>,
  selection: SignalBox<WorkspaceSelection>,
  projectId: Project["id"],
  pendingStore: PendingPermissionsStore,
  messages: SignalBox<Message[] | null>,
  tasks: SignalBox<Task[] | null>,
  onMessagesChanged: () => void,
  onPermissionHint: () => void,
  removed: SignalBox<Agent[]>,
): void {
  /** Out of every list and window; the name stays known. */
  function dropAgent(gone: Agent): void {
    removed.set([...removed().filter((a) => a.id !== gone.id), gone]);
    const list = agents();
    if (list != null) {
      agents.set(list.filter((a) => a.id !== gone.id));
    }
    const sel = selection();
    if (sel != null && sel.type === "agent" && sel.id === gone.id) {
      selection.set({ type: "feed" });
    }
  }
  if (event.type === "agent_saved") {
    if (event.agent.project_id !== projectId) {
      return;
    }
    if (event.agent.removed_at != null) {
      dropAgent(event.agent);
    } else {
      upsertAgent(agents, event.agent);
    }
    return;
  }
  if (event.type === "agent_deleted") {
    const gone = agents()?.find((a) => a.id === event.id);
    if (gone != null) {
      dropAgent({ ...gone, removed_at: Date.now() });
    }
    return;
  }
  if (event.type === "message_saved") {
    if (event.message.project_id !== projectId) {
      return;
    }
    const list = messages();
    if (list != null) {
      messages.set(upsertMessage(list, event.message));
    }
    onMessagesChanged();
    return;
  }
  if (event.type === "task_saved") {
    if (event.task.project_id !== projectId) {
      return;
    }
    const list = tasks();
    if (list != null) {
      tasks.set(upsertTask(list, event.task));
    }
    return;
  }
  if (event.type === "task_deleted") {
    const list = tasks();
    if (list == null) {
      return;
    }
    tasks.set(list.filter((t) => t.id !== event.id));
    return;
  }
  if (event.type === "permission_saved") {
    pendingStore.applySaved(event.request);
    return;
  }
  if (event.type === "agent_event_appended") {
    if (event.event.kind.type === "permission_requested") {
      onPermissionHint();
    }
  }
}

/**
 * Inserts or replaces an agent and re-sorts the list.
 */
export function upsertAgent(
  agents: SignalBox<Agent[] | null>,
  updated: Agent,
): void {
  const list = agents() ?? [];
  agents.set(sortAgents([...list.filter((a) => a.id !== updated.id), updated]));
}
