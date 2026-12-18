import { PROTOCOL_VERSION } from "../src/api/constants";
import type { FakeWebSocket } from "../src/api/fake-socket";
import type {
  Agent,
  AgentEvent,
  ClientMessage,
  CommandOutput,
  LimitState,
  ServerMessage,
} from "../src/generated";
import { SAMPLE_AGENTS } from "../src/features/workspace/sample-agents";

export type LimitsFakeMode = "ok" | "resume_error";

const BACKEND = SAMPLE_AGENTS[2]!;

/**
 * Short realistic timeline ending in `limit_hit` (screenshot / UI harness).
 */
export function sampleLimitTimeline(input: {
  readonly agentId: string;
  readonly resetsAt?: number;
  /** Wire kind for the trailing `limit_hit` (defaults to `window_5h`). */
  readonly kind?: string;
}): AgentEvent[] {
  const agentId = input.agentId;
  const kind = input.kind ?? "window_5h";
  return [
    {
      agent_id: agentId,
      seq: 1,
      at: 1,
      kind: { type: "started" },
    },
    {
      agent_id: agentId,
      seq: 2,
      at: 2,
      kind: {
        type: "assistant_text",
        text: "The failure is the missing-currency case. Updating validation and re-running the suite.",
      },
    },
    {
      agent_id: agentId,
      seq: 3,
      at: 3,
      kind: {
        type: "tool_call",
        call_id: "c1",
        title: "cargo test -p orders",
        tool_kind: "execute",
      },
    },
    {
      agent_id: agentId,
      seq: 4,
      at: 4,
      kind: {
        type: "tool_result",
        call_id: "c1",
        status: "completed",
        output: "48/48 passed",
      },
    },
    {
      agent_id: agentId,
      seq: 5,
      at: 5,
      kind: {
        type: "assistant_text",
        text: "All green. Writing the report for the coordinator.",
      },
    },
    {
      agent_id: agentId,
      seq: 6,
      at: 6,
      kind: {
        type: "limit_hit",
        kind,
        ...(input.resetsAt != null ? { resets_at: input.resetsAt } : {}),
        message:
          kind === "weekly" ? "weekly limit reached" : "5-hour limit reached",
      },
    },
  ];
}

/**
 * Fake daemon replies for limit UI harnesses (auth + tail_events + resume).
 */
export function bindLimitsFakeDaemon(args: {
  readonly socket: FakeWebSocket;
  readonly limits: readonly LimitState[];
  readonly mode?: LimitsFakeMode;
  readonly agent?: Agent;
  readonly events?: readonly AgentEvent[];
  readonly onReady?: () => void;
}): void {
  const mode = args.mode ?? "ok";
  const agent = args.agent ?? BACKEND;
  const events = args.events ?? sampleLimitTimeline({ agentId: agent.id });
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
      reply({
        type: "welcome",
        protocol_version: PROTOCOL_VERSION,
        daemon_version: "0.0.0-test",
      });
      queueMicrotask(() => args.onReady?.());
      return;
    }
    if (message.type !== "request") {
      return;
    }
    const { id, command } = message;
    if (command.type === "tail_events") {
      const page = events
        .filter((e) => e.agent_id === command.agent && e.seq > command.after_seq)
        .slice(0, command.limit);
      replyOk(id, { type: "agent_events", events: page });
      return;
    }
    if (command.type === "list_limits") {
      replyOk(id, { type: "limits", limits: [...args.limits] });
      return;
    }
    if (command.type === "resume_agent_now") {
      if (mode === "resume_error") {
        reply({
          type: "response",
          id,
          outcome: {
            status: "failure",
            error: {
              code: "busy",
              message: "limit reset, but the session could not be resumed",
            },
          },
        });
        return;
      }
      replyOk(id, {
        type: "agent",
        agent: { ...agent, status: { type: "running" } },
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

  function reply(message: ServerMessage): void {
    args.socket.simulateMessage(JSON.stringify(message));
  }

  function replyOk(id: number, output: CommandOutput): void {
    reply({
      type: "response",
      id,
      outcome: { status: "success", output },
    });
  }
}
