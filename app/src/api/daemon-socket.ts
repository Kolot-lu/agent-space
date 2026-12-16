/** Minimal message event shape (nsh has no DOM `MessageEvent` lib). */
type SocketMessageEvent = {
  readonly data?: unknown;
};

/**
 * Opens a short-lived WebSocket, settles exactly once, and always closes the socket.
 */
export function withShortLivedSocket<T>(options: {
  readonly url: string;
  readonly createSocket: ((url: string) => WebSocket) | undefined;
  readonly timeoutMs: number;
  readonly onTimeout: T;
  readonly onOpenFailed: T;
  readonly onOpen?: (socket: WebSocket, finish: (value: T) => void) => void;
  readonly onMessage?: (
    socket: WebSocket,
    event: SocketMessageEvent,
    finish: (value: T) => void,
    clearTimer: () => void,
  ) => void;
  readonly onCloseUnset?: T;
}): Promise<T> {
  const factory = options.createSocket ?? ((u: string) => new WebSocket(u));
  return new Promise((resolve) => {
    let settled = false;
    let socket: WebSocket;
    try {
      socket = factory(options.url);
    } catch {
      resolve(options.onOpenFailed);
      return;
    }
    const finish = (value: T): void => {
      if (settled) {
        return;
      }
      settled = true;
      try {
        socket.close();
      } catch {
        // ignore
      }
      resolve(value);
    };
    const timer = setTimeout(() => finish(options.onTimeout), options.timeoutMs);
    const clearTimer = (): void => {
      clearTimeout(timer);
    };
    if (options.onOpen != null) {
      socket.addEventListener("open", () => {
        options.onOpen!(socket, finish);
      });
    }
    if (options.onMessage != null) {
      socket.addEventListener("message", (event) => {
        options.onMessage!(
          socket,
          event as SocketMessageEvent,
          finish,
          clearTimer,
        );
      });
    }
    socket.addEventListener("error", () => {
      clearTimer();
      finish(options.onTimeout);
    });
    socket.addEventListener("close", () => {
      clearTimer();
      if (!settled) {
        finish(options.onCloseUnset ?? options.onTimeout);
      }
    });
  });
}

/** UI `hello` frame for short-lived daemon sockets. */
export function helloMessage(
  token: string,
  protocolVersion: number,
  clientName: string,
): {
  readonly type: "hello";
  readonly protocol_version: number;
  readonly token: string;
  readonly client: string;
} {
  return {
    type: "hello",
    protocol_version: protocolVersion,
    token,
    client: clientName,
  };
}

/** Sends JSON; returns false when `send` throws. */
export function trySendJson(socket: WebSocket, value: unknown): boolean {
  try {
    socket.send(JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}
