import type { Message, ProjectId } from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/** Default page size for `list_messages`. */
export const DEFAULT_LIST_MESSAGES_LIMIT = 200;

/**
 * Lists mailbox messages for a project (`list_messages`).
 */
export async function listMessages(
  client: DaemonClient,
  project: ProjectId,
  limit: number = DEFAULT_LIST_MESSAGES_LIMIT,
): Promise<Message[]> {
  const outcome = await client.request({
    type: "list_messages",
    project,
    limit,
  });
  return expectOutput(outcome, "messages", "list_messages").messages;
}
