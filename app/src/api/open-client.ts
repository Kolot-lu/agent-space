import type { DaemonClient } from "./client";

/** User-facing copy when a command needs a live daemon socket. */
export const DAEMON_UNREACHABLE = "daemon unreachable";

type Flag = {
  readonly set: (value: boolean) => void;
};

type ErrorFlag = {
  readonly set: (value: string | null) => void;
};

/**
 * Returns `client` when the daemon socket is open; otherwise `null`.
 */
export function openDaemonClient(
  client: DaemonClient | null,
): DaemonClient | null {
  if (client == null || client.status !== "open") {
    return null;
  }
  return client;
}

/**
 * Marks a mutating command busy after an open daemon socket is available.
 * Sets `error` and returns `null` when the socket is down.
 */
export function beginDaemonCommand(
  client: DaemonClient | null,
  busy: Flag,
  error: ErrorFlag,
): DaemonClient | null {
  const open = openDaemonClient(client);
  if (open == null) {
    error.set(DAEMON_UNREACHABLE);
    return null;
  }
  busy.set(true);
  error.set(null);
  return open;
}
