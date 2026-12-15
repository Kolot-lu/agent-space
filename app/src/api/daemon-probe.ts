/** Opens a short-lived WebSocket to see if the UI endpoint accepts connections. */
export async function probeWebSocket(
  url: string,
  createSocket: ((url: string) => WebSocket) | undefined,
): Promise<boolean> {
  const factory = createSocket ?? ((u: string) => new WebSocket(u));
  return new Promise((resolve) => {
    let settled = false;
    let socket: WebSocket;
    try {
      socket = factory(url);
    } catch {
      resolve(false);
      return;
    }
    const finish = (ok: boolean): void => {
      if (settled) {
        return;
      }
      settled = true;
      try {
        socket.close();
      } catch {
        // ignore
      }
      resolve(ok);
    };
    const timer = setTimeout(() => finish(false), 800);
    socket.addEventListener("open", () => {
      clearTimeout(timer);
      finish(true);
    });
    socket.addEventListener("error", () => {
      clearTimeout(timer);
      finish(false);
    });
    socket.addEventListener("close", () => {
      clearTimeout(timer);
      if (!settled) {
        finish(false);
      }
    });
  });
}

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
