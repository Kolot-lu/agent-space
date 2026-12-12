/**
 * Must match `as_protocol::PROTOCOL_VERSION` (not exported by gen-ts yet).
 * If hello is rejected with version_mismatch, bump this after regenerating types.
 */
export const PROTOCOL_VERSION = 1;

/** Default local UI WebSocket endpoint (`as-daemon` bind default). */
export const DEFAULT_UI_HOST = "127.0.0.1";
export const DEFAULT_UI_PORT = 7420;

export function defaultUiUrl(host: string = DEFAULT_UI_HOST, port: number = DEFAULT_UI_PORT): string {
  return `ws://${host}:${port}/ui`;
}

/**
 * Reconnect backoff (ms): 250 → 8s, then stay at the last step.
 * Attempt index is clamped; reset to 0 after a successful welcome.
 */
export const RECONNECT_BACKOFF_MS: readonly number[] = [250, 500, 1000, 2000, 4000, 8000];

export const DEFAULT_CLIENT_NAME = "agent-space-ui";
export const DEFAULT_REQUEST_TIMEOUT_MS = 30_000;
export const DEFAULT_SPAWN_READY_TIMEOUT_MS = 15_000;
export const UI_TOKEN_FILE = "ui.token";
