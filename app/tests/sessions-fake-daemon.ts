import { PROTOCOL_VERSION } from "../src/api/constants";
import type { FakeWebSocket } from "../src/api/fake-socket";
import type {
  Agent,
  AgentEvent,
  AgentEventKind,
  ClientMessage,
  Command,
  CommandOutput,
  ServerMessage,
} from "../src/generated";

function event(agentId: string, seq: number, kind: AgentEventKind): AgentEvent {
  return { agent_id: agentId, seq, at: seq, kind };
}

/**
 * Timeline of a worker that finished a turn, slept after the idle timeout, was woken
 * with a fresh session and slept again because its task was approved.
 */
export function sampleSessionTimeline(agentId: string): AgentEvent[] {
  return [
    event(agentId, 1, { type: "started" }),
    event(agentId, 2, {
      type: "assistant_text",
      text: "Validation for the missing-currency case is in. All 48 order tests pass.",
    }),
    event(agentId, 3, { type: "turn_finished", stop_reason: "end_turn" }),
    event(agentId, 4, {
      type: "session_closed",
      reason: { type: "idle_timeout", minutes: 15 },
    }),
    event(agentId, 5, { type: "user_message", text: "Add a test for zero amounts too.", attachments: [] }),
    event(agentId, 6, { type: "session_resumed", fresh: true }),
    event(agentId, 7, {
      type: "assistant_text",
      text: "Added `rejects_zero_amount`; the suite is green.",
    }),
    event(agentId, 8, { type: "turn_finished", stop_reason: "end_turn" }),
    event(agentId, 9, { type: "session_closed", reason: { type: "task_done" } }),
  ];
}

/**
 * Fake daemon for the agent-session harness: hello, `tail_events`, and the session
 * commands, which answer with the agent in its next status.
 */
export function bindSessionsFakeDaemon(args: {
  readonly socket: FakeWebSocket;
  readonly agents: readonly Agent[];
  readonly events: readonly AgentEvent[];
  readonly onCommand?: (command: Command) => void;
  readonly onReady?: () => void;
}): void {
  const originalSend = args.socket.send.bind(args.socket);
  args.socket.send = (data: string) => {
    originalSend(data);
    handle(data);
  };

  function handle(raw: string): void {
    let message: ClientMessage;
    try {
      message = JSON.parse(raw) as ClientMessage;
    } catch {
      return;
    }
    if (message.type === "hello") {
      reply({ type: "welcome", protocol_version: PROTOCOL_VERSION, daemon_version: "0.0.0-test" });
      queueMicrotask(() => args.onReady?.());
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    queueMicrotask(() => args.onCommand?.(command));
    if (command.type === "tail_events") {
      const page = args.events
        .filter((e) => e.agent_id === command.agent && e.seq > command.after_seq)
        .slice(0, command.limit);
      replyOk(id, { type: "agent_events", events: page });
      return;
    }
    if (
      command.type === "sleep_agent" ||
      command.type === "wake_agent" ||
      command.type === "start_queued_now"
    ) {
      const agent = args.agents.find((a) => a.id === command.agent);
      if (agent != null) {
        const status = command.type === "sleep_agent" ? { type: "asleep" as const } : { type: "idle" as const };
        replyOk(id, { type: "agent", agent: { ...agent, status } });
      }
      return;
    }
    reply({
      type: "response",
      id,
      outcome: { status: "failure", error: { code: "internal", message: "not needed" } },
    });
  }

  function reply(message: ServerMessage): void {
    args.socket.simulateMessage(JSON.stringify(message));
  }

  function replyOk(id: number, output: CommandOutput): void {
    reply({ type: "response", id, outcome: { status: "success", output } });
  }
}
