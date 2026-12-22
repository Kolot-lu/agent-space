import type {
  ControlClientMessage,
  ControlEvent,
  ControlOutcome,
  ControlRequest,
  ControlServerMessage,
} from "../generated";
import type { ConnStatus } from "./client";
import {
  DEFAULT_CLIENT_NAME,
  DEFAULT_REQUEST_TIMEOUT_MS,
  PROTOCOL_VERSION,
  defaultControlUrl,
} from "./constants";
import { DaemonError } from "./errors";
import { createReconnectScheduler } from "./reconnect";

/** What the Devices screen needs from the sidecar link. */
export type SidecarClient = {
  readonly start: () => void;
  readonly stop: () => void;
  readonly request: (request: ControlRequest) => Promise<ControlOutcome>;
  readonly subscribe: (handler: (event: ControlEvent) => void) => () => void;
  /** Called with `true` after each welcome and `false` when the link drops. */
  readonly onLink: (handler: (up: boolean) => void) => () => void;
  readonly status: () => ConnStatus;
};

export type SidecarClientOptions = {
  /** Sidecar token (`connect.token`); never logged. */
  readonly token: string;
  readonly url?: string;
  readonly clientName?: string;
  readonly requestTimeoutMs?: number;
  readonly createSocket?: (url: string) => WebSocket;
};

type Pending = {
  readonly resolve: (outcome: ControlOutcome) => void;
  readonly reject: (error: DaemonError) => void;
  readonly timer: ReturnType<typeof setTimeout>;
};

/** Control-socket client: hello with the sidecar token, request/response, status events, reconnect. */
export function createSidecarClient(options: SidecarClientOptions): SidecarClient {
  const url = options.url ?? defaultControlUrl();
  const timeoutMs = options.requestTimeoutMs ?? DEFAULT_REQUEST_TIMEOUT_MS;
  const createSocket = options.createSocket ?? ((u: string) => new WebSocket(u));
  const pending = new Map<number, Pending>();
  const eventHandlers = new Set<(event: ControlEvent) => void>();
  const linkHandlers = new Set<(up: boolean) => void>();
  let socket: WebSocket | null = null;
  let status: ConnStatus = "idle";
  let wanted = false;
  let generation = 0;
  let nextId = 1;

  const setStatus = (next: ConnStatus): void => {
    const wasOpen = status === "open";
    status = next;
    if (next === "open") {
      linkHandlers.forEach((h) => h(true));
    } else if (wasOpen) {
      linkHandlers.forEach((h) => h(false));
    }
  };

  const failAll = (error: DaemonError): void => {
    for (const entry of pending.values()) {
      clearTimeout(entry.timer);
      entry.reject(error);
    }
    pending.clear();
  };

  const reconnect = createReconnectScheduler({
    autoReconnect: true,
    isWanted: () => wanted,
    connect: () => openSocket(),
  });

  function handle(raw: string): void {
    let message: ControlServerMessage;
    try {
      message = JSON.parse(raw) as ControlServerMessage;
    } catch {
      return;
    }
    if (message.type === "welcome") {
      reconnect.resetAttempts();
      setStatus("open");
    } else if (message.type === "rejected") {
      setStatus("error");
      failAll(DaemonError.fromApiError(message.error));
      socket?.close();
    } else if (message.type === "response") {
      const entry = pending.get(message.id);
      if (entry != null) {
        pending.delete(message.id);
        clearTimeout(entry.timer);
        entry.resolve(message.outcome);
      }
    } else if (message.type === "event") {
      eventHandlers.forEach((h) => h(message.event));
    }
  }

  function bind(ws: WebSocket, gen: number): void {
    ws.addEventListener("open", () => {
      if (gen !== generation) {
        return;
      }
      setStatus("authenticating");
      const hello: ControlClientMessage = {
        type: "hello",
        protocol_version: PROTOCOL_VERSION,
        token: options.token,
        client: options.clientName ?? DEFAULT_CLIENT_NAME,
      };
      ws.send(JSON.stringify(hello));
    });
    ws.addEventListener("message", (event) => {
      if (gen === generation) {
        handle(String((event as { data?: unknown }).data));
      }
    });
    ws.addEventListener("close", () => {
      if (gen !== generation) {
        return;
      }
      socket = null;
      failAll(new DaemonError("disconnected", "sidecar connection closed"));
      if (status !== "error") {
        setStatus("closed");
      }
      reconnect.schedule();
    });
    ws.addEventListener("error", () => {
      if (gen === generation) {
        ws.close();
      }
    });
  }

  function openSocket(): void {
    generation += 1;
    reconnect.clear();
    socket?.close();
    setStatus("connecting");
    try {
      socket = createSocket(url);
    } catch {
      socket = null;
      setStatus("closed");
      reconnect.schedule();
      return;
    }
    bind(socket, generation);
  }

  function request(body: ControlRequest): Promise<ControlOutcome> {
    if (status !== "open" || socket == null) {
      return Promise.reject(new DaemonError("disconnected", "sidecar is not connected"));
    }
    const id = nextId;
    nextId += 1;
    const frame: ControlClientMessage = { type: "request", id, request: body };
    return new Promise<ControlOutcome>((resolve, reject) => {
      const timer = setTimeout(() => {
        pending.delete(id);
        reject(new DaemonError("request_timeout", `request ${id} timed out`, { detail: String(id) }));
      }, timeoutMs);
      pending.set(id, { resolve, reject, timer });
      try {
        socket!.send(JSON.stringify(frame));
      } catch (error) {
        clearTimeout(timer);
        pending.delete(id);
        reject(new DaemonError("disconnected", "failed to send request", { cause: error }));
      }
    });
  }

  return {
    start: () => {
      wanted = true;
      reconnect.resetAttempts();
      openSocket();
    },
    stop: () => {
      wanted = false;
      reconnect.clear();
      generation += 1;
      failAll(new DaemonError("disconnected", "client stopped"));
      socket?.close();
      socket = null;
      setStatus("closed");
    },
    request,
    subscribe: (handler) => {
      eventHandlers.add(handler);
      return () => {
        eventHandlers.delete(handler);
      };
    },
    onLink: (handler) => {
      linkHandlers.add(handler);
      return () => {
        linkHandlers.delete(handler);
      };
    },
    status: () => status,
  };
}
