import { NO_PENDING_WORK } from "../../api";
import type { DaemonClient, DaemonRunInfo, QuitChoice, StopDaemonResult } from "../../api";
import type { BackgroundDaemonOps } from "./controller";
import type { QuitApp } from "./quit-hook";

/** Records what the background session asked of the app (tests, harnesses). */
export type FakeQuitApp = QuitApp & {
  readonly calls: string[];
  /** Fires the registered quit-request listener. */
  readonly request: () => void;
};

export function fakeQuitApp(): FakeQuitApp {
  const calls: string[] = [];
  let listener: (() => void) | null = null;
  return {
    calls,
    onQuitRequest: (next) => {
      listener = next;
      return () => {
        listener = null;
      };
    },
    quit: () => calls.push("quit"),
    cancelQuitRequest: () => calls.push("cancel"),
    request: () => listener?.(),
  };
}

/** Daemon state the fake ops answer from; `log` records every call. */
export type FakeDaemonState = {
  /** Working agents. */
  working: number;
  /** Running or queued commands. */
  commands: number;
  /** Answer of a non-forced stop; default: busy while anything works. */
  stopAnswer?: StopDaemonResult;
  /** Make every stop / keep call throw. */
  failing?: boolean;
  choice: QuitChoice;
  sidecar: boolean;
  readonly log: string[];
};

export function fakeDaemonState(patch: Partial<FakeDaemonState> = {}): FakeDaemonState {
  return { working: 0, commands: 0, choice: "ask", sidecar: true, log: [], ...patch };
}

export function fakeDaemonOps(state: FakeDaemonState): BackgroundDaemonOps {
  const guard = (name: string) => {
    state.log.push(name);
    if (state.failing === true) {
      throw new Error("daemon gone");
    }
  };
  return {
    pendingWork: async () => ({
      ...NO_PENDING_WORK,
      working_agents: state.working,
      commands: state.commands,
    }),
    stop: async (_client, force) => {
      guard(force ? "stop:force" : "stop");
      if (force) {
        state.working = 0;
        state.commands = 0;
        return "stopped";
      }
      return state.stopAnswer ?? (state.working + state.commands > 0 ? "busy" : "stopped");
    },
    keepRunning: async (_client, keep) => guard(`keep:${keep}`),
    sidecarUp: async () => state.sidecar,
    loadChoice: async () => state.choice,
    saveChoice: async (choice) => {
      state.log.push(`save:${choice}`);
      state.choice = choice;
    },
  };
}

/** A client object that only reports being open. */
export function openFakeClient(): DaemonClient {
  return { status: "open" } as unknown as DaemonClient;
}

export const APP_RUN: DaemonRunInfo = { startedBy: "app", startedAtMs: 0 };
