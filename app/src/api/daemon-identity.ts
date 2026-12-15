import process from "process";
import type { ClientMessage, ServerMessage } from "../generated";
import { DEFAULT_CLIENT_NAME, PROTOCOL_VERSION } from "./constants";
import type { EnsureDaemonOptions, RunFn } from "./daemon-types";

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

/** Short-lived hello; returns the remote daemon's `build_id` from Welcome. */
export async function handshakeBuildId(
  url: string,
  token: string,
  createSocket: ((url: string) => WebSocket) | undefined,
): Promise<string | null> {
  const factory = createSocket ?? ((u: string) => new WebSocket(u));
  return new Promise((resolve) => {
    let settled = false;
    let socket: WebSocket;
    try {
      socket = factory(url);
    } catch {
      resolve(null);
      return;
    }
    const finish = (value: string | null): void => {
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
    const timer = setTimeout(() => finish(null), 2_000);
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
        finish(null);
      }
    });
    socket.addEventListener("message", (event) => {
      clearTimeout(timer);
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
    });
    socket.addEventListener("error", () => {
      clearTimeout(timer);
      finish(null);
    });
    socket.addEventListener("close", () => {
      clearTimeout(timer);
      if (!settled) {
        finish(null);
      }
    });
  });
}
