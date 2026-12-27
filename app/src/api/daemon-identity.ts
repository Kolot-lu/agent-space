import process from "process";
import type { ServerMessage } from "../generated";
import { DEFAULT_CLIENT_NAME, PROTOCOL_VERSION } from "./constants";
import type { EnsureDaemonOptions, RunFn } from "./daemon-types";
import { helloMessage, trySendJson, withShortLivedSocket } from "./daemon-socket";

/**
 * Parses `kas --version` output (`kas 0.0.0 (<git>+<mtime>:<size>)`) into the build identity.
 */
export function parseKasVersionBuildId(versionOutput: string): string | null {
  const match = /\(([^)]+)\)\s*$/.exec(versionOutput.trim());
  if (match === null || match[1] === undefined || match[1].length === 0) {
    return null;
  }
  return match[1];
}

/** Runs local `kas --version` (or injected `run`) and parses the build identity. */
export async function readLocalBuildId(
  binary: string,
  options: EnsureDaemonOptions,
): Promise<string | null> {
  const runImpl =
    options.run ??
    ((command, args, runOptions) =>
      (process as unknown as { run: RunFn }).run(command, args, runOptions));
  try {
    const result = await runImpl(binary, ["--version"], { timeoutMs: 5_000 });
    return parseKasVersionBuildId(result.stdout || result.stderr);
  } catch (error) {
    console.warn("kas: failed to run --version", error);
    return null;
  }
}

/**
 * Short-lived hello; returns the remote daemon's `build_id` from Welcome, `null` when it
 * answers without one (or refuses the hello), `undefined` when it does not answer in time.
 */
export async function handshakeBuildId(
  url: string,
  token: string,
  createSocket: ((url: string) => WebSocket) | undefined,
): Promise<string | null | undefined> {
  return withShortLivedSocket<string | null | undefined>({
    url,
    createSocket,
    timeoutMs: 2_000,
    onTimeout: undefined,
    onOpenFailed: undefined,
    onOpen: (socket, finish) => {
      if (
        !trySendJson(socket, helloMessage(token, PROTOCOL_VERSION, DEFAULT_CLIENT_NAME))
      ) {
        finish(null);
      }
    },
    onMessage: (_socket, event, finish, clearTimer) => {
      clearTimer();
      try {
        const message = JSON.parse(String((event as { data?: unknown }).data)) as ServerMessage;
        if (message.type === "welcome") {
          finish(message.build_id ?? null);
          return;
        }
      } catch {
        // ignore parse errors
      }
      finish(null);
    },
  });
}
