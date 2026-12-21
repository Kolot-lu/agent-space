import type { ClientMessage, ServerMessage } from "../src/generated";

type RequestMessage = Extract<ClientMessage, { type: "request" }>;

/**
 * Answers reviewer policy and task-review list commands for the review fake.
 * Returns true when the command was handled.
 */
export function handleReviewerCommand(args: {
  readonly message: RequestMessage;
  readonly reply: (message: ServerMessage) => void;
}): boolean {
  const { command, id } = args.message;
  if (command.type === "get_reviewer_policy") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "reviewer_policy", policy: { enabled: false } },
      },
    });
    return true;
  }
  if (command.type === "list_task_reviews") {
    args.reply({
      type: "response",
      id,
      outcome: {
        status: "success",
        output: { type: "task_reviews", reviews: [] },
      },
    });
    return true;
  }
  return false;
}
