import type { Agent, AgentId } from "../../generated";
import type { SwitcherScreenId } from "../switcher";
import type { WorkspaceSelection } from "./workspace-selection";

type SelectionSignal = {
  (): WorkspaceSelection;
  set(value: WorkspaceSelection): void;
};

type AgentsSignal = {
  (): Agent[] | null;
};

type ErrorSignal = {
  set(value: string | null): void;
};

/**
 * Selection helpers for the project workspace screen.
 */
export function createWorkspaceNav(options: {
  readonly agents: AgentsSignal;
  readonly selection: SelectionSignal;
  readonly error: ErrorSignal;
  readonly setSwitcherOpen: (open: boolean) => void;
  readonly setNewAgentOpen: (open: boolean) => void;
}) {
  function coordinator(): Agent | null {
    return options.agents()?.find((a) => a.kind === "coordinator") ?? null;
  }

  function selectedAgent(): Agent | null {
    const sel = options.selection();
    if (sel.type !== "agent") {
      return null;
    }
    return options.agents()?.find((a) => a.id === sel.id) ?? null;
  }

  function selectAgent(agent: Agent): void {
    options.error.set(null);
    if (agent.kind === "coordinator") {
      options.selection.set({ type: "feed" });
      return;
    }
    options.selection.set({ type: "agent", id: agent.id });
  }

  function selectAgentById(agentId: AgentId): void {
    const agent = options.agents()?.find((a) => a.id === agentId);
    if (agent != null) {
      selectAgent(agent);
    }
  }

  function clearAndSelect(next: WorkspaceSelection): void {
    options.error.set(null);
    options.selection.set(next);
  }

  function selectScreen(id: SwitcherScreenId): void {
    clearAndSelect({ type: id });
  }

  function openNewAgent(): void {
    options.setSwitcherOpen(false);
    options.setNewAgentOpen(true);
  }

  function existingNames(): readonly string[] {
    return (options.agents() ?? []).map((agent) => agent.name);
  }

  return {
    coordinator,
    selectedAgent,
    selectAgent,
    selectAgentById,
    clearAndSelect,
    selectScreen,
    openNewAgent,
    existingNames,
  };
}
