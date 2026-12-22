import type {
  Agent,
  ClientMessage,
  Overlap,
  ServerMessage,
  Task,
} from "../src/generated";

type RequestMessage = Extract<ClientMessage, { type: "request" }>;

/**
 * Handles idle list_* commands shared by the tasks-review fake daemon.
 * Returns true when the command was handled.
 */
export function handleReviewListCommand(args: {
  readonly message: RequestMessage;
  readonly agents: readonly Agent[];
  readonly tasks: Task[];
  readonly overlaps?: readonly Overlap[];
  readonly reply: (message: ServerMessage) => void;
}): boolean {
  const { command, id } = args.message;
  if (command.type === "list_agents") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "agents", agents: [...args.agents] },
      },
    });
    return true;
  }
  if (command.type === "list_tasks") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "tasks", tasks: args.tasks },
      },
    });
    return true;
  }
  if (command.type === "get_overlaps") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "overlaps", overlaps: [...(args.overlaps ?? [])] },
      },
    });
    return true;
  }
  if (command.type === "list_messages") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "messages", messages: [] },
      },
    });
    return true;
  }
  if (command.type === "list_pending_permissions") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "permissions", requests: [] },
      },
    });
    return true;
  }
  if (command.type === "tail_events") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "agent_events", events: [] },
      },
    });
    return true;
  }
  return false;
}
