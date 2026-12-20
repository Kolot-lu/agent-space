import { PROTOCOL_VERSION } from "../src/api/constants";
import type { FakeWebSocket } from "../src/api/fake-socket";
import { sampleSnapshot } from "../src/features/commands";
import type {
  ClientMessage,
  CommandLimits,
  CommandRun,
  ServerMessage,
} from "../src/generated";
import { defaultResourceView } from "./resources-default-view";

/**
 * Answers hello / commands / system load / set_command_limits for harnesses.
 */
export function bindMemoryGuardFakeDaemon(input: {
  readonly socket: FakeWebSocket;
  readonly onReady: () => void;
  readonly getLimits: () => CommandLimits;
  readonly getRuns: () => CommandRun[];
  readonly getRam: () => number;
  readonly onLimitsSaved: (limits: CommandLimits) => void;
}): void {
  const originalSend = input.socket.send.bind(input.socket);
  input.socket.send = (data: string) => {
    originalSend(data);
    handleMessage(data);
  };

  function reply(message: ServerMessage): void {
    queueMicrotask(() =>
      input.socket.simulateMessage(JSON.stringify(message)),
    );
  }

  function handleMessage(raw: string): void {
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
      queueMicrotask(() => input.onReady());
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    if (command.type === "set_command_limits") {
      input.onLimitsSaved(command.limits);
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: {
            type: "system_load",
            snapshot: {
              ...sampleSnapshot({
                ram: input.getRam(),
                cpu: 70,
                heavy: command.limits.heavy_cap,
              }),
              limits: command.limits,
            },
          },
        },
      });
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
            snapshot: {
              ...sampleSnapshot({ ram: input.getRam(), cpu: 70 }),
              limits: input.getLimits(),
            },
          },
        },
      });
      return;
    }
    if (command.type === "get_resources") {
      reply({
        type: "response",
        id,
        outcome: {
          status: "success",
          output: {
            type: "resources",
            view: defaultResourceView(input.getLimits(), "manual"),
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
          output: { type: "commands", commands: input.getRuns() },
        },
      });
      return;
    }
    if (
      command.type === "list_providers" ||
      command.type === "list_models" ||
      command.type === "get_model_settings"
    ) {
      reply({
        type: "response",
        id,
        outcome: {
          status: "failure",
          error: { code: "internal", message: "not needed" },
        },
      });
    }
  }
}
