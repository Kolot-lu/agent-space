/**
 * Which local KAS this app talks to. The only reader of the `KAS_DATA_DIR`, `KAS_PORT` and
 * `KAS_DEV_ISOLATED` variables; with none set the app uses the installed daemon's defaults.
 */

/** Default ports: the daemon's UI endpoint and the `kas connect` sidecar. */
export const DEFAULT_UI_PORT = 7420;
export const DEFAULT_SIDECAR_PORT = 7430;

export type InstanceEnv = {
  readonly KAS_DATA_DIR?: string;
  readonly KAS_PORT?: string;
  readonly KAS_DEV_ISOLATED?: string;
};

export type Instance = {
  /** A development instance that shares no daemon with the installed KAS. */
  readonly isolated: boolean;
  /** Daemon data dir from the environment; null means the platform default. */
  readonly dataDir: string | null;
  readonly uiPort: number;
  /** `KAS_PORT` + 1 when the port is overridden. */
  readonly sidecarPort: number;
  /** Prefix for the app's own stored keys, which instances of one app id share. */
  readonly storagePrefix: string;
};

/**
 * Reads the instance settings. An unusable `KAS_PORT`, or isolated mode without its own data
 * dir and port, throws: falling back to the defaults would reach the live daemon.
 */
export function currentInstance(env: InstanceEnv = process.env): Instance {
  const isolated = env.KAS_DEV_ISOLATED === "1";
  const dataDir = env.KAS_DATA_DIR || null;
  const port = parsePort(env.KAS_PORT);
  const uiPort = port ?? DEFAULT_UI_PORT;
  if (isolated && (dataDir === null || port === null || uiPort === DEFAULT_UI_PORT)) {
    throw new Error("KAS_DEV_ISOLATED needs KAS_DATA_DIR and a KAS_PORT of its own");
  }
  return {
    isolated,
    dataDir,
    uiPort,
    sidecarPort: port === null ? DEFAULT_SIDECAR_PORT : port + 1,
    storagePrefix: isolated ? `dev:${uiPort}:` : "",
  };
}

function parsePort(value: string | undefined): number | null {
  if (value === undefined || value === "") {
    return null;
  }
  const port = Number(value);
  // The sidecar takes the next port up.
  if (!Number.isInteger(port) || port < 1 || port > 65534) {
    throw new Error(`KAS_PORT is not a usable port: ${value}`);
  }
  return port;
}
