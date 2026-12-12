import type {
  ClientMessage,
  Command,
  Event,
  Outcome,
  RequestId,
  ServerMessage,
} from "../generated";
import {
  DEFAULT_CLIENT_NAME,
  DEFAULT_REQUEST_TIMEOUT_MS,
  PROTOCOL_VERSION,
  RECONNECT_BACKOFF_MS,
  defaultUiUrl,
} from "./constants";
import { DaemonError } from "./errors";

export type ConnStatus =
  | "idle"
  | "connecting"
  | "authenticating"
  | "open"
  | "closed"
  | "error";

export type DaemonClientOptions = {
  /** UI token (from `ui.token` / ensureDaemon). */
  token: string;
  url?: string;
  clientName?: string;
  protocolVersion?: number;
  autoReconnect?: boolean;
  requestTimeoutMs?: number;
  /** Injected for tests (mock WebSocket). */
  createSocket?: (url: string) => WebSocket;
  onStatus?: (status: ConnStatus) => void;
  onEvent?: (event: Event) => void;
  onError?: (error: DaemonError) => void;
  onWelcome?: (info: { protocolVersion: number; daemonVersion: string }) => void;
};

type Pending = {
  resolve: (outcome: Outcome) => void;
  reject: (error: DaemonError) => void;
  timer: ReturnType<typeof setTimeout>;
};

/**
 * Owns one daemon WebSocket: hello/auth, request correlation, event fan-out,
 * and reconnect with backoff (see {@link RECONNECT_BACKOFF_MS}).
 */
export function createDaemonClient(options: DaemonClientOptions) {
  const url = options.url ?? defaultUiUrl();
  const clientName = options.clientName ?? DEFAULT_CLIENT_NAME;
  const protocolVersion = options.protocolVersion ?? PROTOCOL_VERSION;
  const autoReconnect = options.autoReconnect ?? true;
  const requestTimeoutMs = options.requestTimeoutMs ?? DEFAULT_REQUEST_TIMEOUT_MS;
  const createSocket = options.createSocket ?? ((u: string) => new WebSocket(u));

  let socket: WebSocket | null = null;
  let status: ConnStatus = "idle";
  let wanted = false;
  let attempt = 0;
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  let generation = 0;
  let nextRequestId = 1;
  const pending = new Map<RequestId, Pending>();
  const eventHandlers = new Set<(event: Event) => void>();

  function setStatus(next: ConnStatus): void {
    status = next;
    options.onStatus?.(next);
  }

  function clearReconnectTimer(): void {
    if (reconnectTimer !== null) {
      clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
  }

  function failPending(error: DaemonError): void {
    for (const entry of pending.values()) {
      clearTimeout(entry.timer);
      entry.reject(error);
    }
    pending.clear();
  }

  function scheduleReconnect(): void {
    clearReconnectTimer();
    if (!wanted || !autoReconnect) {
      return;
    }
    const delay = RECONNECT_BACKOFF_MS[Math.min(attempt, RECONNECT_BACKOFF_MS.length - 1)];
    attempt += 1;
    reconnectTimer = setTimeout(() => {
      reconnectTimer = null;
      openSocket();
    }, delay);
  }

  function sendJson(message: ClientMessage): void {
    if (socket === null || socket.readyState !== WebSocket.OPEN) {
      throw new DaemonError("disconnected", "socket is not open");
    }
    socket.send(JSON.stringify(message));
  }

  function handleServerMessage(raw: string): void {
    let message: ServerMessage;
    try {
      message = JSON.parse(raw) as ServerMessage;
    } catch (error) {
      const err = new DaemonError("bad_frame", "invalid server JSON", { cause: error });
      options.onError?.(err);
      return;
    }
    switch (message.type) {
      case "welcome":
        attempt = 0;
        setStatus("open");
        options.onWelcome?.({
          protocolVersion: message.protocol_version,
          daemonVersion: message.daemon_version,
        });
        break;
      case "rejected": {
        const err = DaemonError.fromApiError(message.error);
        setStatus("error");
        options.onError?.(err);
        wanted = autoReconnect;
        try {
          socket?.close();
        } catch {
          // ignore
        }
        break;
      }
      case "response": {
        const entry = pending.get(message.id);
        if (!entry) {
          break;
        }
        pending.delete(message.id);
        clearTimeout(entry.timer);
        entry.resolve(message.outcome);
        break;
      }
      case "event":
        options.onEvent?.(message.event);
        for (const handler of eventHandlers) {
          handler(message.event);
        }
        break;
      default:
        break;
    }
  }

  function openSocket(): void {
    const gen = ++generation;
    clearReconnectTimer();
    if (socket !== null) {
      try {
        socket.close();
      } catch {
        // ignore close races while reconnecting
      }
      socket = null;
    }
    setStatus("connecting");
    let ws: WebSocket;
    try {
      ws = createSocket(url);
    } catch (error) {
      setStatus("closed");
      options.onError?.(
        new DaemonError("not_reachable", `failed to open ${url}`, { cause: error, detail: url }),
      );
      scheduleReconnect();
      return;
    }
    socket = ws;
    ws.addEventListener("open", () => {
      if (gen !== generation) {
        return;
      }
      setStatus("authenticating");
      const hello: ClientMessage = {
        type: "hello",
        protocol_version: protocolVersion,
        token: options.token,
        client: clientName,
      };
      try {
        ws.send(JSON.stringify(hello));
      } catch (error) {
        options.onError?.(
          new DaemonError("disconnected", "failed to send hello", { cause: error }),
        );
        try {
          ws.close();
        } catch {
          // ignore
        }
      }
    });
    ws.addEventListener("message", (event) => {
      if (gen !== generation) {
        return;
      }
      const data = (event as { data?: unknown }).data;
      handleServerMessage(String(data));
    });
    ws.addEventListener("close", () => {
      if (gen !== generation) {
        return;
      }
      socket = null;
      failPending(new DaemonError("disconnected", "connection closed"));
      if (status !== "error") {
        setStatus("closed");
      }
      scheduleReconnect();
    });
    ws.addEventListener("error", () => {
      if (gen !== generation) {
        return;
      }
      try {
        ws.close();
      } catch {
        // close after error is best-effort
      }
    });
  }

  function start(): void {
    wanted = true;
    attempt = 0;
    openSocket();
  }

  function stop(): void {
    wanted = false;
    clearReconnectTimer();
    generation += 1;
    failPending(new DaemonError("disconnected", "client stopped"));
    if (socket !== null) {
      try {
        socket.close();
      } catch {
        // ignore
      }
      socket = null;
    }
    setStatus("closed");
  }

  function request(command: Command, timeoutMs: number = requestTimeoutMs): Promise<Outcome> {
    if (status !== "open") {
      return Promise.reject(new DaemonError("disconnected", "client is not authenticated"));
    }
    const id = nextRequestId as RequestId;
    nextRequestId += 1;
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
        sendJson(message);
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

  function subscribe(handler: (event: Event) => void): () => void {
    eventHandlers.add(handler);
    return () => {
      eventHandlers.delete(handler);
    };
  }

  function dispose(): void {
    stop();
    eventHandlers.clear();
  }

  return {
    start,
    stop,
    request,
    subscribe,
    dispose,
    get status(): ConnStatus {
      return status;
    },
    get url(): string {
      return url;
    },
  };
}

export type DaemonClient = ReturnType<typeof createDaemonClient>;
