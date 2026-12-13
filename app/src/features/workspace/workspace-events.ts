import { signal } from "nsh";
import type { Agent, Event, Project } from "../../generated";
import type { PendingPermissionsStore } from "../permissions";
import type { WorkspaceSelection } from "./agents-sidebar";
import { sortAgents } from "./sort-agents";

/**
 * Applies a daemon push event to workspace agent / selection / pending state.
 */
export function applyWorkspaceEvent(
  event: Event,
  agents: ReturnType<typeof signal<Agent[] | null>>,
  selection: ReturnType<typeof signal<WorkspaceSelection>>,
  projectId: Project["id"],
  pendingStore: PendingPermissionsStore,
  onMessagesChanged: () => void,
  onPermissionHint: () => void,
): void {
  if (event.type === "agent_saved") {
    if (event.agent.project_id !== projectId) {
      return;
    }
    upsertAgent(agents, event.agent);
    return;
  }
  if (event.type === "agent_deleted") {
    const list = agents();
    if (list == null) {
      return;
    }
    const next = list.filter((a) => a.id !== event.id);
    agents.set(next);
    const sel = selection();
    if (sel != null && sel.type === "agent" && sel.id === event.id) {
      selection.set({ type: "feed" });
    }
    return;
  }
  if (event.type === "message_saved") {
    if (event.message.project_id !== projectId) {
      return;
    }
    onMessagesChanged();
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
  agents: ReturnType<typeof signal<Agent[] | null>>,
  updated: Agent,
): void {
  const list = agents() ?? [];
  agents.set(sortAgents([...list.filter((a) => a.id !== updated.id), updated]));
}
