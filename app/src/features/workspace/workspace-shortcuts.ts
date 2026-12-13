import { cleanup, keymap } from "nsh";
import type { Agent } from "../../generated";
import { resolveNthAgent } from "../switcher";

export type WorkspaceShortcutHandlers = {
  readonly toggleSwitcher: () => void;
  readonly selectAgent: (agent: Agent) => void;
  readonly agents: () => readonly Agent[] | null;
};

/**
 * Binds Cmd/Ctrl+K and Cmd/Ctrl+1..9 for the workspace lifetime.
 */
export function bindWorkspaceShortcuts(
  handlers: WorkspaceShortcutHandlers,
): void {
  const bindings: Record<string, () => void> = {
    "mod+k": () => handlers.toggleSwitcher(),
  };
  for (let n = 1; n <= 9; n += 1) {
    const index = n;
    bindings[`mod+${index}`] = () => {
      const list = handlers.agents() ?? [];
      const agent = resolveNthAgent(list, index);
      if (agent != null) {
        handlers.selectAgent(agent);
      }
    };
  }
  const unbind = keymap.bind(bindings);
  cleanup(unbind);
}
