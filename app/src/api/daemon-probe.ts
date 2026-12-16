import { withShortLivedSocket } from "./daemon-socket";

/** Opens a short-lived WebSocket to see if the UI endpoint accepts connections. */
export async function probeWebSocket(
  url: string,
  createSocket: ((url: string) => WebSocket) | undefined,
): Promise<boolean> {
  return withShortLivedSocket({
    url,
    createSocket,
    timeoutMs: 800,
    onTimeout: false,
    onOpenFailed: false,
    onOpen: (_socket, finish) => {
      finish(true);
    },
  });
}

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
