import type { ClientMessage, Command, ServerMessage } from "../generated";
import {
  DEFAULT_CLIENT_NAME,
  DEFAULT_SPAWN_READY_TIMEOUT_MS,
  DEFAULT_UI_HOST,
  PROTOCOL_VERSION,
} from "./constants";
import { handshakeBuildId, readLocalBuildId } from "./daemon-identity";
import { helloMessage, trySendJson, withShortLivedSocket } from "./daemon-socket";
import type { EnsureDaemonOptions, EnsureDaemonResult } from "./daemon-types";
import { probeWebSocket, sleep } from "./daemon-probe";
import { DaemonError } from "./errors";
import { currentInstance } from "./instance";

type SpawnAndWait = (
  binary: string,
  host: string,
  port: number,
  url: string,
  options: EnsureDaemonOptions,
) => Promise<EnsureDaemonResult>;

/** Outdated builds already reported as kept, so retries do not repeat the warning. */
const reportedBusy = new Set<string>();

/**
 * When a daemon is already reachable: compare build ids and restart if outdated. An isolated
 * instance only touches a daemon that accepts its own token; any other one gets no shutdown.
 */
export async function ensureCurrentBuild(
  url: string,
  binary: string,
  options: EnsureDaemonOptions,
  spawnAndWait: SpawnAndWait,
): Promise<EnsureDaemonResult> {
  const localBuildId = await readLocalBuildId(binary, options);
  const probeBuild =
    options.probeBuildId ?? ((u, token) => handshakeBuildId(u, token, options.createSocket));
  const remoteBuildId = await probeBuild(url, options.token);
  // A busy daemon can be slow to answer. That is no sign of an old build, so it is left alone.
  if (remoteBuildId === undefined) {
    console.warn("kas: the daemon did not answer in time; keeping it");
    return { kind: "unanswered" };
  }
  if (remoteBuildId === null && (options.isolated ?? currentInstance().isolated)) {
    throw new DaemonError(
      "unauthorized",
      `another daemon answers on ${url}; set KAS_PORT to a free port`,
      { detail: url },
    );
  }
  if (localBuildId !== null && remoteBuildId !== null && localBuildId === remoteBuildId) {
    return { kind: "already_running" };
  }
  if (localBuildId === null) {
    console.warn("kas: could not read local build id; keeping the reachable daemon");
    return { kind: "already_running" };
  }
  const requestShutdown =
    options.requestShutdown ??
    ((u, token, force) => sendShutdown(u, token, options.createSocket, force));
  const shutdown = await requestShutdown(url, options.token, options.forceShutdown === true);
  if (shutdown === "busy") {
    const build = `${url} ${remoteBuildId}`;
    if (!reportedBusy.has(build)) {
      reportedBusy.add(build);
      console.warn("kas: running daemon is outdated but work is pending; keeping it");
    }
    return { kind: "outdated_busy" };
  }
  if (shutdown !== "ok") {
    console.warn("kas: failed to shut down outdated daemon; keeping it");
    return { kind: "outdated_busy" };
  }
  const probe = options.isReachable ?? ((u) => probeWebSocket(u, options.createSocket));
  const readyTimeoutMs = options.readyTimeoutMs ?? DEFAULT_SPAWN_READY_TIMEOUT_MS;
  const freeDeadline = Date.now() + readyTimeoutMs;
  while (Date.now() < freeDeadline) {
    if (!(await probe(url))) {
      break;
    }
    await sleep(100);
  }
  if (await probe(url)) {
    console.warn("kas: outdated daemon did not release the port; keeping it");
    return { kind: "outdated_busy" };
  }
  const spawned = await spawnAndWait(
    binary,
    options.host ?? DEFAULT_UI_HOST,
    options.port ?? currentInstance().uiPort,
    url,
    options,
  );
  if (spawned.kind === "spawned") {
    return { kind: "restarted", pid: spawned.pid };
  }
  return spawned;
}

/**
 * Asks the running daemon to shut down via the UI `shutdown` command; `force` ends its work
 * first (older daemons ignore the flag).
 */
export async function sendShutdown(
  url: string,
  token: string,
  createSocket: ((url: string) => WebSocket) | undefined,
  force = false,
): Promise<"ok" | "busy" | "failed"> {
  return withShortLivedSocket<"ok" | "busy" | "failed">({
    url,
    createSocket,
    timeoutMs: 5_000,
    onTimeout: "failed",
    onOpenFailed: "failed",
    onOpen: (socket, finish) => {
      if (
        !trySendJson(socket, helloMessage(token, PROTOCOL_VERSION, DEFAULT_CLIENT_NAME))
      ) {
        finish("failed");
      }
    },
    onMessage: (socket, event, finish, clearTimer) => {
      let message: ServerMessage;
      try {
        message = JSON.parse(String((event as { data?: unknown }).data)) as ServerMessage;
      } catch {
        clearTimer();
        finish("failed");
        return;
      }
      if (message.type === "welcome") {
        const command: Command = force ? { type: "shutdown", force } : { type: "shutdown" };
        const request: ClientMessage = {
          type: "request",
          id: 1,
          command,
        };
        if (!trySendJson(socket, request)) {
          clearTimer();
          finish("failed");
        }
        return;
      }
      if (message.type === "response" && message.id === 1) {
        clearTimer();
        if (message.outcome.status === "success") {
          finish("ok");
          return;
        }
        if (message.outcome.error.code === "busy") {
          finish("busy");
          return;
        }
        finish("failed");
      }
    },
  });
}
