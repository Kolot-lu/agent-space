import type {
  ClientMessage,
  Event,
  Outcome,
  RequestId,
  ServerMessage,
} from "../generated";
import {
  DEFAULT_CLIENT_NAME,
  DEFAULT_REQUEST_TIMEOUT_MS,
  PROTOCOL_VERSION,
  defaultUiUrl,
} from "./constants";
import { runInfoOf, type DaemonRunInfo } from "./daemon-lifecycle";
import { DaemonError } from "./errors";
import { createEventHub } from "./event-hub";
import {
  createMaintenanceSession,
  isMaintenanceFrame,
  type MaintenanceSession,
} from "./maintenance";
import { createPendingRequests } from "./pending-requests";
import { createReconnectScheduler } from "./reconnect";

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
  /** Id of the remote device this client talks to; omitted for this device. */
  device?: string;
  requestTimeoutMs?: number;
  /** Injected for tests: reconnect waits and the time after which they start over. */
  backoffMs?: readonly number[];
  stableMs?: number;
  /** Injected for tests (mock WebSocket). */
  createSocket?: (url: string) => WebSocket;
  onStatus?: (status: ConnStatus) => void;
  onEvent?: (event: Event) => void;
  onError?: (error: DaemonError) => void;
  /** A welcomed connection closed on its own: why, and when the client retries. */
  onDrop?: (drop: { reason: string; retryMs: number | null }) => void;
  /** Sees every response outcome before the caller does. */
  onOutcome?: (outcome: Outcome) => void;
  onWelcome?: (info: {
    protocolVersion: number;
    daemonVersion: string;
    buildId?: string;
    run: DaemonRunInfo;
  }) => void;
};

type CloseDetails = { readonly code?: number; readonly reason?: string };

/** "code 1006, Space limit exceeded": whatever the socket said about why it closed. */
function closeReason(close: CloseDetails | undefined, failure: string): string {
  const parts = [
    close?.code == null ? "" : `code ${close.code}`,
    close?.reason ?? "",
    failure,
  ].filter((part) => part !== "");
  return parts.length === 0 ? "no reason given" : parts.join(", ");
}

/**
 * Owns one daemon WebSocket: hello/auth, request correlation, event fan-out,
 * and reconnect with backoff.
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
  let generation = 0;
  let nextRequestId = 1;
  /** The current socket got a welcome, so losing it is a drop worth reporting. */
  let welcomed = false;
  const events = createEventHub();
  let maintenance = createMaintenanceSession(sendRaw);

  const statusListeners = new Set<(status: ConnStatus) => void>();

  function setStatus(next: ConnStatus): void {
    status = next;
    options.onStatus?.(next);
    for (const listener of [...statusListeners]) {
      listener(next);
    }
  }

  function sendRaw(text: string): void {
    if (socket === null || socket.readyState !== WebSocket.OPEN) {
      throw new DaemonError("disconnected", "socket is not open");
    }
    socket.send(text);
  }

  const sendJson = (message: ClientMessage): void => sendRaw(JSON.stringify(message));

  const pending = createPendingRequests({
    isOpen: () => status === "open",
    send: sendJson,
    allocateId: () => {
      const id = nextRequestId as RequestId;
      nextRequestId += 1;
      return id;
    },
    defaultTimeoutMs: requestTimeoutMs,
  });

  const reconnect = createReconnectScheduler({
    autoReconnect,
    backoffMs: options.backoffMs,
    stableMs: options.stableMs,
    isWanted: () => wanted,
    connect: () => {
      openSocket();
    },
  });

  function handleServerMessage(raw: string): void {
    let message: ServerMessage;
    try {
      const parsed: unknown = JSON.parse(raw);
      if (isMaintenanceFrame(parsed)) {
        maintenance.onFrame(parsed);
        return;
      }
      message = parsed as ServerMessage;
    } catch (error) {
      const err = new DaemonError("bad_frame", "invalid server JSON", { cause: error });
      options.onError?.(err);
      return;
    }
    switch (message.type) {
      case "welcome":
        welcomed = true;
        reconnect.markOpen();
        setStatus("open");
        options.onWelcome?.({
          protocolVersion: message.protocol_version,
          daemonVersion: message.daemon_version,
          buildId: message.build_id,
          run: runInfoOf(message),
        });
        break;
      case "rejected": {
        const err = DaemonError.fromApiError(message.error);
        setStatus("error");
        options.onError?.(err);
        wanted = autoReconnect;
        if (err.kind === "version_mismatch") {
          break; // the daemon keeps this socket open for a maintenance session
        }
        try {
          socket?.close();
        } catch {
          // ignore
        }
        break;
      }
      case "response":
        options.onOutcome?.(message.outcome);
        pending.settle(message.id, message.outcome);
        break;
      case "event":
        options.onEvent?.(message.event);
        events.emit(message.event);
        break;
      default:
        break;
    }
  }

  function openSocket(): void {
    const gen = ++generation;
    reconnect.clear();
    if (socket !== null) {
      try {
        socket.close();
      } catch {
        // ignore close races while reconnecting
      }
      socket = null;
    }
    maintenance.close();
    maintenance = createMaintenanceSession(sendRaw);
    setStatus("connecting");
    let ws: WebSocket;
    try {
      ws = createSocket(url);
    } catch (error) {
      setStatus("closed");
      options.onError?.(
        new DaemonError("not_reachable", `failed to open ${url}`, { cause: error, detail: url }),
      );
      reconnect.schedule();
      return;
    }
    socket = ws;
    bindSocket(ws, gen);
  }

  function bindSocket(ws: WebSocket, gen: number): void {
    let failure = "";
    welcomed = false;
    ws.addEventListener("open", () => {
      if (gen !== generation) {
        return;
      }
      setStatus("authenticating");
      sendHello(ws);
    });
    ws.addEventListener("message", (event) => {
      if (gen !== generation) {
        return;
      }
      const data = (event as { data?: unknown }).data;
      handleServerMessage(String(data));
    });
    ws.addEventListener("close", (event) => {
      if (gen !== generation) {
        return;
      }
      socket = null;
      maintenance.close();
      pending.failAll(new DaemonError("disconnected", "connection closed"));
      if (status !== "error") {
        setStatus("closed");
      }
      const retryMs = reconnect.schedule();
      if (welcomed) {
        welcomed = false;
        const reason = closeReason(event as CloseDetails | undefined, failure);
        console.warn(`kas: daemon connection lost: ${reason}`);
        options.onDrop?.({ reason, retryMs });
      }
    });
    ws.addEventListener("error", (event) => {
      if (gen !== generation) {
        return;
      }
      failure = (event as { message?: string } | undefined)?.message ?? "";
      try {
        ws.close();
      } catch {
        // close after error is best-effort
      }
    });
  }

  function sendHello(ws: WebSocket): void {
    const hello: ClientMessage = {
      type: "hello",
      protocol_version: protocolVersion,
      token: options.token,
      client: clientName,
    };
    try {
      ws.send(JSON.stringify(hello));
    } catch (error) {
      options.onError?.(new DaemonError("disconnected", "failed to send hello", { cause: error }));
      try {
        ws.close();
      } catch {
        // ignore
      }
    }
  }

  function start(): void {
    wanted = true;
    reconnect.resetAttempts();
    openSocket();
  }

  function stop(): void {
    wanted = false;
    reconnect.clear();
    generation += 1;
    pending.failAll(new DaemonError("disconnected", "client stopped"));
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

  function dispose(): void {
    stop();
    events.clear();
    statusListeners.clear();
  }

  return {
    start,
    stop,
    request: pending.request,
    subscribe: events.subscribe,
    /** Tells `listener` every later status; returns how to stop. */
    watchStatus(listener: (status: ConnStatus) => void): () => void {
      statusListeners.add(listener);
      return () => {
        statusListeners.delete(listener);
      };
    },
    /** Delivers an event to subscribers as if the daemon had pushed it. */
    inject: events.emit,
    dispose,
    get status(): ConnStatus {
      return status;
    },
    get url(): string {
      return url;
    },
    /** Maintenance session of the current socket (live after a version mismatch). */
    get maintenance(): MaintenanceSession {
      return maintenance;
    },
    /** Remote device id, or undefined for this device. */
    get device(): string | undefined {
      return options.device;
    },
  };
}

export type DaemonClient = ReturnType<typeof createDaemonClient>;
