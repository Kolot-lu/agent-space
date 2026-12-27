export type SpawnFn = (
  command: string,
  args: string[],
  options?: { cwd?: string; lines?: boolean },
) => { pid: number | null; on: (event: string, handler: (...args: unknown[]) => void) => unknown };

export type RunFn = (
  command: string,
  args: string[],
  options?: { cwd?: string; timeoutMs?: number },
) => Promise<{ code: number | null; stdout: string; stderr: string }>;

/** Where the daemon program came from: `KAS_BINARY`/option, PATH, the install folder, or the app package. */
export type DaemonSource = "env" | "path" | "install_folder" | "bundled";

export type EnsureDaemonOptions = {
  /** Daemon binary; default `KAS_BINARY`, else `kas` from PATH (see `daemonBinary`). */
  binary?: string;
  host?: string;
  port?: number;
  /** Directory for SQLite + `ui.token` (same layout as `kas-daemon` data dir). */
  dataDir: string;
  /** UI auth token passed as `--token` when spawning. */
  token: string;
  /** Working directory for the child (must sit under an `fs.write` root). */
  cwd?: string;
  readyTimeoutMs?: number;
  /** Told which source the lookup chose (`env`, `path`, `install_folder`, `bundled`). */
  onSource?: (source: DaemonSource) => void;
  /** Injected for tests. */
  spawn?: SpawnFn;
  /** Injected `process.run` for `kas --version` (tests). */
  run?: RunFn;
  /** Injected probe; default tries a short WebSocket open. */
  isReachable?: (url: string) => Promise<boolean>;
  createSocket?: (url: string) => WebSocket;
  /** Injected handshake; default opens a socket, hellos, returns `build_id`. */
  probeBuildId?: (url: string, token: string) => Promise<string | null | undefined>;
  /** Injected shutdown; default sends `Command::Shutdown` over a short-lived client. */
  requestShutdown?: (
    url: string,
    token: string,
    force: boolean,
  ) => Promise<"ok" | "busy" | "failed">;
  /**
   * An outdated daemon is stopped with `force` (its agents and other work end): only after the
   * user confirmed the restart.
   */
  forceShutdown?: boolean;
  /** Development instance: never stop a daemon that rejects the token; default from the env. */
  isolated?: boolean;
};

export type EnsureDaemonResult =
  | { kind: "already_running" }
  | { kind: "spawned"; pid: number | null }
  | { kind: "restarted"; pid: number | null }
  | { kind: "outdated_busy" }
  /** Something listens but did not answer the hello in time: its build is unknown. */
  | { kind: "unanswered" };
