import type { ClientMessage, Command, Outcome, RequestId } from "../generated";
import { DaemonError } from "./errors";

type Pending = {
  resolve: (outcome: Outcome) => void;
  reject: (error: DaemonError) => void;
  timer: ReturnType<typeof setTimeout>;
};

/**
 * Correlates `request` frames with `response` outcomes by id.
 */
export function createPendingRequests(options: {
  isOpen: () => boolean;
  send: (message: ClientMessage) => void;
  allocateId: () => RequestId;
  defaultTimeoutMs: number;
}) {
  const pending = new Map<RequestId, Pending>();

  function failAll(error: DaemonError): void {
    for (const entry of pending.values()) {
      clearTimeout(entry.timer);
      entry.reject(error);
    }
    pending.clear();
  }

  function settle(id: RequestId, outcome: Outcome): void {
    const entry = pending.get(id);
    if (!entry) {
      return;
    }
    pending.delete(id);
    clearTimeout(entry.timer);
    entry.resolve(outcome);
  }

  function request(command: Command, timeoutMs: number = options.defaultTimeoutMs): Promise<Outcome> {
    if (!options.isOpen()) {
      return Promise.reject(new DaemonError("disconnected", "client is not authenticated"));
    }
    const id = options.allocateId();
    const message: ClientMessage = { type: "request", id, command };
    return new Promise<Outcome>((resolve, reject) => {
      const timer = setTimeout(() => {
        pending.delete(id);
        reject(
          new DaemonError("request_timeout", `request ${id} timed out after ${timeoutMs}ms`, {
            detail: String(id),
          }),
        );
      }, timeoutMs);
      pending.set(id, { resolve, reject, timer });
      try {
        options.send(message);
      } catch (error) {
        clearTimeout(timer);
        pending.delete(id);
        reject(
          error instanceof DaemonError
            ? error
            : new DaemonError("disconnected", "failed to send request", { cause: error }),
        );
      }
    });
  }

  return { failAll, settle, request };
}

export type PendingRequests = ReturnType<typeof createPendingRequests>;
