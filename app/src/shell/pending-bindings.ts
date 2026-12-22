import { signal } from "nsh";
import type { AgentId } from "../generated";

/**
 * Count of pending permission requests plus the handlers the open workspace
 * registers so the top bar can jump to them.
 */
export function createPendingBindings(firstAgentId: (provider: string) => AgentId | null) {
  const count = signal(0);
  let openFirst: (() => void) | null = null;
  let openAgent: ((agentId: AgentId) => void) | null = null;
  return {
    count,
    setCount: (value: number): void => count.set(Math.max(0, value)),
    bindOpenFirst: (handler: (() => void) | null): void => {
      openFirst = handler;
    },
    openFirst: (): void => openFirst?.(),
    bindOpenAgent: (handler: ((agentId: AgentId) => void) | null): void => {
      openAgent = handler;
    },
    openFirstWaiting: (provider: string): void => {
      const agentId = firstAgentId(provider);
      if (agentId != null) {
        openAgent?.(agentId);
      }
    },
    /** Open an agent of the workspace, if one has registered. */
    openAgent: (agentId: AgentId): void => openAgent?.(agentId),
    reset: (): void => {
      count.set(0);
      openFirst = null;
      openAgent = null;
    },
  };
}
