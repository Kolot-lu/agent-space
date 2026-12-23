import type {
  MaintenanceDaemon,
  MaintenanceHello,
  MaintenanceReply,
  MaintenanceRequest,
  MaintenanceStatus,
} from "../generated";
import { DaemonError } from "./errors";

/** Frames the daemon sends on a maintenance session after a version mismatch. */
export type MaintenanceFrame = MaintenanceHello | MaintenanceReply;

/** How long to wait for `maintenance_hello` after the mismatch rejection. */
export const MAINTENANCE_HELLO_TIMEOUT_MS = 3000;
/** How long one maintenance request may take (an apply returns once it starts). */
export const MAINTENANCE_REQUEST_TIMEOUT_MS = 30_000;

/** True for the two maintenance frame shapes (they have no `type` field). */
export function isMaintenanceFrame(value: unknown): value is MaintenanceFrame {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  return "maintenance_hello" in value || "maintenance_status" in value;
}

type Waiter<T> = {
  readonly resolve: (value: T) => void;
  readonly reject: (error: Error) => void;
  readonly timer: ReturnType<typeof setTimeout>;
};

/**
 * Talks the frozen maintenance protocol over a socket the daemon kept open after
 * rejecting the hello. Feed it frames with {@link MaintenanceSession.onFrame}
 * and give it a way to send text.
 */
export function createMaintenanceSession(send: (text: string) => void) {
  let daemon: MaintenanceDaemon | null = null;
  let helloWaiter: Waiter<MaintenanceDaemon | null> | null = null;
  const replyWaiters: Waiter<MaintenanceStatus>[] = [];

  function onFrame(frame: MaintenanceFrame): void {
    if ("maintenance_hello" in frame) {
      daemon = frame.maintenance_hello;
      const waiter = helloWaiter;
      helloWaiter = null;
      if (waiter != null) {
        clearTimeout(waiter.timer);
        waiter.resolve(daemon);
      }
      return;
    }
    const waiter = replyWaiters.shift();
    if (waiter != null) {
      clearTimeout(waiter.timer);
      waiter.resolve(frame.maintenance_status);
    }
  }

  /** The hello facts, or null when the daemon sends none in time (older daemon). */
  function hello(timeoutMs = MAINTENANCE_HELLO_TIMEOUT_MS): Promise<MaintenanceDaemon | null> {
    if (daemon != null) {
      return Promise.resolve(daemon);
    }
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        helloWaiter = null;
        resolve(null);
      }, timeoutMs);
      helloWaiter = { resolve, reject, timer };
    });
  }

  function request(message: MaintenanceRequest): Promise<MaintenanceStatus> {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        const index = replyWaiters.findIndex((w) => w.timer === timer);
        if (index >= 0) {
          replyWaiters.splice(index, 1);
        }
        reject(new DaemonError("request_timeout", "maintenance request timed out"));
      }, MAINTENANCE_REQUEST_TIMEOUT_MS);
      replyWaiters.push({ resolve, reject, timer });
      try {
        send(JSON.stringify(message));
      } catch (error) {
        clearTimeout(timer);
        replyWaiters.pop();
        reject(new DaemonError("disconnected", "maintenance socket is closed", { cause: error }));
      }
    });
  }

  function close(): void {
    const error = new DaemonError("disconnected", "maintenance session closed");
    for (const waiter of replyWaiters.splice(0)) {
      clearTimeout(waiter.timer);
      waiter.reject(error);
    }
    if (helloWaiter != null) {
      clearTimeout(helloWaiter.timer);
      helloWaiter.resolve(null);
      helloWaiter = null;
    }
  }

  return {
    onFrame,
    hello,
    close,
    status: () => request({ maintenance: "status" }),
    check: () => request({ maintenance: "check" }),
    apply: (version: string) => request({ maintenance: "apply", version }),
  };
}

export type MaintenanceSession = ReturnType<typeof createMaintenanceSession>;
