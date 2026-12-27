import { computed, signal, untracked } from "nsh";
import type { AgentId } from "../generated";

/**
 * Count of pending permission requests plus the handlers the open workspace
 * registers so the top bar can jump to them.
 */
export function createPendingBindings(firstAgentId: (provider: string) => AgentId | null) {
  // The open workspace binds where its count comes from; the count follows it (no effect writes).
  const source = signal<{ readonly read: () => number } | null>(null);
  const count = computed(() => Math.max(0, source()?.read() ?? 0));
  let openFirst: (() => void) | null = null;
  let openAgent: ((agentId: AgentId) => void) | null = null;
  /** The question a pressed item points at; the workspace takes it, mounted or not yet. */
  const question = signal<string | null>(null);
  return {
    count,
    question,
    openQuestion: (id: string): void => question.set(id),
    clearQuestion: (): void => question.set(null),
    /** Follow `read` as the count; the returned function unbinds it if it is still bound. */
    bindCount: (read: () => number): (() => void) => {
      const bound = { read };
      source.set(bound);
      return () => {
        if (untracked(source) === bound) {
          source.set(null);
        }
      };
    },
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
      source.set(null);
      openFirst = null;
      openAgent = null;
      question.set(null);
    },
  };
}
