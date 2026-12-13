import { signal } from "nsh";
import { setPermissionMode, type DaemonClient } from "../../api";
import type { Agent, PermissionMode } from "../../generated";

/**
 * In-flight state for changing one agent's permission mode from a selector.
 */
export type PermissionModeChange = {
  readonly busy: () => boolean;
  readonly error: () => string | null;
  readonly clearError: () => void;
  /**
   * Sends `set_permission_mode` unless `mode` is already the agent's mode. On failure the error is
   * kept for display; the new value itself arrives later through the agent update.
   */
  readonly apply: (
    client: DaemonClient,
    agent: Agent,
    mode: PermissionMode,
  ) => Promise<void>;
};

/**
 * Creates the busy/error state shared by the Feed and agent-detail selectors.
 */
export function createPermissionModeChange(): PermissionModeChange {
  const busy = signal(false);
  const error = signal<string | null>(null);
  return {
    busy,
    error,
    clearError: () => error.set(null),
    async apply(client, agent, mode) {
      if (mode === agent.permission_mode) {
        return;
      }
      busy.set(true);
      error.set(null);
      try {
        await setPermissionMode(client, agent.id, mode);
      } catch (err) {
        error.set(err instanceof Error ? err.message : String(err));
      } finally {
        busy.set(false);
      }
    },
  };
}
