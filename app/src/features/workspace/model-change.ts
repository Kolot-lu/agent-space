import { signal } from "nsh";
import { errorMessage, setAgentModel, type DaemonClient } from "../../api";
import type { Agent, ModelChoice } from "../../generated";
import { choicesEqual } from "../settings/model-catalog";

/**
 * In-flight state for switching one agent's model or reasoning effort from the composer.
 */
export type ModelChange = {
  /**
   * The choice being applied: shown at once, dropped when the switch fails, and kept after
   * success until the agent update carrying it arrives (see `settle`).
   */
  readonly pending: () => ModelChoice | null;
  /** Drops the pending choice once the agent itself runs it. */
  readonly settle: (current: ModelChoice) => void;
  readonly busy: () => boolean;
  readonly error: () => string | null;
  readonly clearError: () => void;
  /**
   * Sends `set_agent_model` unless the agent already runs this choice. On failure the label
   * reverts and the error is kept for display.
   */
  readonly apply: (
    client: DaemonClient,
    agent: Agent,
    model: string,
    effort?: string,
  ) => Promise<void>;
};

export function createModelChange(): ModelChange {
  const pending = signal<ModelChoice | null>(null);
  const busy = signal(false);
  const error = signal<string | null>(null);
  return {
    pending,
    busy,
    error,
    clearError: () => error.set(null),
    settle(current) {
      const choice = pending();
      if (choice != null && !busy() && choicesEqual(current, choice)) {
        // Outside the running effect: writing a signal from inside one reruns the graph.
        queueMicrotask(() => pending.set(null));
      }
    },
    async apply(client, agent, model, effort) {
      const next: ModelChoice = {
        provider: agent.model.provider,
        model,
        ...(effort != null && effort !== "" ? { reasoning_effort: effort } : {}),
      };
      if (choicesEqual(agent.model, next)) {
        return;
      }
      pending.set(next);
      busy.set(true);
      error.set(null);
      try {
        const updated = await setAgentModel(client, agent.id, model, effort);
        pending.set(updated.model);
      } catch (err) {
        pending.set(null);
        error.set(errorMessage(err));
      } finally {
        busy.set(false);
      }
    },
  };
}
