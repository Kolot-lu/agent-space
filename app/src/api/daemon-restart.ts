import type { ClientMessage, Command, ServerMessage } from "../generated";
import {
  DEFAULT_CLIENT_NAME,
  DEFAULT_SPAWN_READY_TIMEOUT_MS,
  DEFAULT_UI_HOST,
  DEFAULT_UI_PORT,
  PROTOCOL_VERSION,
} from "./constants";
import { handshakeBuildId, readLocalBuildId } from "./daemon-identity";
import type { EnsureDaemonOptions, EnsureDaemonResult } from "./daemon-types";
import { probeWebSocket, sleep } from "./daemon-probe";

type SpawnAndWait = (
  binary: string,
  host: string,
  port: number,
  url: string,
  options: EnsureDaemonOptions,
) => Promise<EnsureDaemonResult>;

/**
 * When a daemon is already reachable: compare build ids and restart if outdated.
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
  if (localBuildId !== null && remoteBuildId !== null && localBuildId === remoteBuildId) {
    return { kind: "already_running" };
  }
  if (localBuildId === null) {
    console.warn("kas: could not read local build id; keeping the reachable daemon");
    return { kind: "already_running" };
  }
  const requestShutdown =
    options.requestShutdown ?? ((u, token) => sendShutdown(u, token, options.createSocket));
  const shutdown = await requestShutdown(url, options.token);
  if (shutdown === "busy") {
    console.warn("kas: running daemon is outdated but agents are busy; keeping it");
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
    options.port ?? DEFAULT_UI_PORT,
    url,
    options,
  );
  if (spawned.kind === "spawned") {
    return { kind: "restarted", pid: spawned.pid };
  }
  return spawned;
}

/** Asks the running daemon to shut down via the UI `shutdown` command. */
export async function sendShutdown(
  url: string,
  token: string,
  createSocket: ((url: string) => WebSocket) | undefined,
): Promise<"ok" | "busy" | "failed"> {
  const factory = createSocket ?? ((u: string) => new WebSocket(u));
  return new Promise((resolve) => {
    let settled = false;
    let socket: WebSocket;
    try {
      socket = factory(url);
    } catch {
      resolve("failed");
      return;
    }
    const finish = (value: "ok" | "busy" | "failed"): void => {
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
    const timer = setTimeout(() => finish("failed"), 5_000);
    socket.addEventListener("open", () => {
      const hello: ClientMessage = {
        type: "hello",
        protocol_version: PROTOCOL_VERSION,
        token,
        client: DEFAULT_CLIENT_NAME,
      };
      try {
        socket.send(JSON.stringify(hello));
      } catch {
        clearTimeout(timer);
        finish("failed");
      }
    });
    socket.addEventListener("message", (event) => {
      let message: ServerMessage;
      try {
        message = JSON.parse(String((event as { data?: unknown }).data)) as ServerMessage;
      } catch {
        clearTimeout(timer);
        finish("failed");
        return;
      }
      if (message.type === "welcome") {
        const command: Command = { type: "shutdown" };
        const request: ClientMessage = {
          type: "request",
          id: 1,
          command,
        };
        try {
          socket.send(JSON.stringify(request));
        } catch {
          clearTimeout(timer);
          finish("failed");
        }
        return;
      }
      if (message.type === "response" && message.id === 1) {
        clearTimeout(timer);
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
    });
    socket.addEventListener("error", () => {
      clearTimeout(timer);
      finish("failed");
    });
    socket.addEventListener("close", () => {
      clearTimeout(timer);
      if (!settled) {
        finish("failed");
      }
    });
  });
}
