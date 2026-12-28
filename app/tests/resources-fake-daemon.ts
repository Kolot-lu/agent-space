import { PROTOCOL_VERSION } from "../src/api/constants";
import { sampleSnapshot } from "../src/features/commands";
import type {
  ClientMessage,
  Command,
  CommandLimits,
  ServerMessage,
  SessionPolicy,
} from "../src/generated";
import type { FakeWebSocket } from "../src/api/fake-socket";
import {
  sampleResourceView,
  viewForProfile,
  type ResourceViewSample,
} from "./resources-sample";

export type ResourcesFakeState = {
  view: ResourceViewSample;
  session?: SessionPolicy;
};

/** Daemon defaults: workers sleep after 15 min, coordinators after 60, automatic cap. */
export const SAMPLE_SESSION_POLICY: SessionPolicy = {
  worker_idle_minutes: 15,
  coordinator_idle_minutes: 60,
  sleep_on_task_done: true,
  live_cap: { type: "auto" },
};

const SAMPLE_AUTO_CAP = 6;

/**
 * In-memory daemon for Settings › Resources profile tests.
 */
export function bindResourcesFakeDaemon(options: {
  readonly socket: FakeWebSocket;
  readonly state: ResourcesFakeState;
  readonly onCommand: (command: Command) => void;
}): { pushChanged: () => void } {
  const { socket, state } = options;

  function reply(message: ServerMessage): void {
    queueMicrotask(() => socket.simulateMessage(JSON.stringify(message)));
  }

  function replyView(id: number): void {
    reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "resources", view: state.view },
      },
    });
  }

  function pushChanged(): void {
    reply({
      type: "event",
      event: { type: "resources_changed", view: state.view },
    });
  }

  const originalSend = socket.send.bind(socket);
  socket.send = (data: string) => {
    originalSend(data);
    handleClientMessage(data);
  };

  function handleClientMessage(raw: string): void {
    let message: ClientMessage;
    try {
      message = JSON.parse(raw) as ClientMessage;
    } catch {
      return;
    }
    if (message.type === "hello") {
      reply({
        type: "welcome",
        protocol_version: PROTOCOL_VERSION,
        daemon_version: "0.0.0-test",
      });
      return;
    }
    if (message.type !== "request") {
      return;
    }
    options.onCommand(message.command);
    answer(message.id, message.command);
  }

  function replyPolicy(id: number): void {
    reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: {
          type: "session_policy",
          policy: state.session ?? SAMPLE_SESSION_POLICY,
          auto_cap: SAMPLE_AUTO_CAP,
        },
      },
    });
  }

  function answer(id: number, command: Command): void {
    if (command.type === "get_session_policy") {
      replyPolicy(id);
      return;
    }
    if (command.type === "set_session_policy") {
      state.session = command.policy;
      replyPolicy(id);
      return;
    }
    if (command.type === "get_resources") {
      replyView(id);
      return;
    }
    if (command.type === "set_device_profile") {
      state.view = viewForProfile(state.view, command.profile);
      replyView(id);
      pushChanged();
      return;
    }
    if (command.type === "set_fast_indexing") {
      state.view = { ...state.view, fast_indexing: command.enabled };
      replyView(id);
      pushChanged();
      return;
    }
    if (command.type === "set_light_lane") {
      state.view = { ...state.view, light_lane: command.enabled };
      replyView(id);
      pushChanged();
      return;
    }
    if (command.type === "use_automatic_limits") {
      const auto = state.view.auto_limits;
      state.view = {
        ...state.view,
        limits_mode: "auto",
        limits: auto,
      };
      replyView(id);
      pushChanged();
      return;
    }
    if (command.type === "set_command_limits") {
      state.view = {
        ...state.view,
        limits_mode: "manual",
        limits: command.limits,
      };
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: {
            type: "system_load",
            snapshot: snapshotFor(command.limits),
          },
        },
      });
      pushChanged();
      return;
    }
    if (command.type === "get_system_load") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: {
            type: "system_load",
            snapshot: snapshotFor(state.view.limits),
          },
        },
      });
      return;
    }
    if (command.type === "list_commands") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: { type: "commands", commands: [] },
        },
      });
    }
  }

  return { pushChanged };
}

function snapshotFor(limits: CommandLimits) {
  return {
    ...sampleSnapshot({ ram: 42, cpu: 18, heavy: limits.heavy_cap }),
    limits,
  };
}

export { sampleResourceView };
