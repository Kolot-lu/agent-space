import { DEFAULT_SIDECAR_PORT, DEFAULT_UI_PORT, currentInstance } from "./instance";

export { DEFAULT_SIDECAR_PORT, DEFAULT_UI_PORT };

/**
 * Must match `kas_protocol::PROTOCOL_VERSION` (not exported by gen-ts yet).
 * If hello is rejected with version_mismatch, bump this after regenerating types.
 */
export const PROTOCOL_VERSION = 1;

/** Default local UI WebSocket endpoint (`kas-daemon` bind default). */
export const DEFAULT_UI_HOST = "127.0.0.1";

export function defaultUiUrl(
  host: string = DEFAULT_UI_HOST,
  port: number = currentInstance().uiPort,
): string {
  return `ws://${host}:${port}/ui`;
}

/**
 * Reconnect backoff (ms): 250 → 8s, then stay at the last step.
 * Attempt index is clamped; reset to 0 once a connection stayed open for
 * {@link RECONNECT_STABLE_MS}.
 */
export const RECONNECT_BACKOFF_MS: readonly number[] = [250, 500, 1000, 2000, 4000, 8000];

/** How long after a welcome a connection counts as stable. */
export const RECONNECT_STABLE_MS = 30_000;

export const DEFAULT_CLIENT_NAME = "kas-ui";
export const DEFAULT_REQUEST_TIMEOUT_MS = 30_000;
/** A daemon that does not know a command never answers it; folder creation is quick otherwise. */
export const CREATE_DIR_TIMEOUT_MS = 10_000;
export const DEFAULT_SPAWN_READY_TIMEOUT_MS = 15_000;
export const UI_TOKEN_FILE = "ui.token";

/** Default loopback endpoint of the `kas connect` sidecar. */
export const DEFAULT_SIDECAR_HOST = "127.0.0.1";
export const CONNECT_TOKEN_FILE = "connect.token";
export const DEVICES_FILE = "devices.json";

export function defaultControlUrl(
  host: string = DEFAULT_SIDECAR_HOST,
  port: number = currentInstance().sidecarPort,
): string {
  return `ws://${host}:${port}/control`;
}

/** Sidecar proxy to one remote device's `/ui` (contract §6). */
export function deviceUiUrl(
  device: string,
  host: string = DEFAULT_SIDECAR_HOST,
  port: number = currentInstance().sidecarPort,
): string {
  return `ws://${host}:${port}/devices/${encodeURIComponent(device)}/ui`;
}
