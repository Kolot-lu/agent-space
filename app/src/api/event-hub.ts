import type { Event } from "../generated";

/**
 * Fan-out for daemon `event` frames (client `onEvent` plus subscribers).
 */
export function createEventHub() {
  const handlers = new Set<(event: Event) => void>();

  function subscribe(handler: (event: Event) => void): () => void {
    handlers.add(handler);
    return () => {
      handlers.delete(handler);
    };
  }

  function emit(event: Event): void {
    for (const handler of handlers) {
      handler(event);
    }
  }

  function clear(): void {
    handlers.clear();
  }

  return { subscribe, emit, clear };
}

export type EventHub = ReturnType<typeof createEventHub>;
