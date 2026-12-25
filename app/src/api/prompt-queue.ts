import type {
  AgentId,
  PromptDelivery,
  QueuedPromptDto,
  QueuedPromptId,
} from "../generated";
import type { DaemonClient } from "./client";
import { expectOutput } from "./expect-output";

/**
 * Messages waiting for an agent's running turn to end, oldest first (`list_queued_prompts`).
 */
export async function listQueuedPrompts(
  client: DaemonClient,
  agent: AgentId,
): Promise<QueuedPromptDto[]> {
  const outcome = await client.request({ type: "list_queued_prompts", agent });
  return expectOutput(outcome, "queued_prompts", "list_queued_prompts")
    .prompts;
}

/**
 * Replaces the text of a message that has not been sent yet (`update_queued_prompt`).
 */
export async function updateQueuedPrompt(
  client: DaemonClient,
  prompt: QueuedPromptId,
  text: string,
): Promise<QueuedPromptDto> {
  const outcome = await client.request({
    type: "update_queued_prompt",
    prompt,
    text,
  });
  return expectOutput(outcome, "queued_prompt", "update_queued_prompt").prompt;
}

/**
 * Drops one queued message (`remove_queued_prompt`).
 */
export async function removeQueuedPrompt(
  client: DaemonClient,
  prompt: QueuedPromptId,
): Promise<void> {
  const outcome = await client.request({ type: "remove_queued_prompt", prompt });
  expectOutput(outcome, "done", "remove_queued_prompt");
}

/**
 * Drops every queued message of an agent (`clear_prompt_queue`).
 */
export async function clearPromptQueue(
  client: DaemonClient,
  agent: AgentId,
): Promise<void> {
  const outcome = await client.request({ type: "clear_prompt_queue", agent });
  expectOutput(outcome, "done", "clear_prompt_queue");
}

/**
 * Sends the queued messages of an idle agent now, joined into one prompt (`send_queued_now`).
 */
export async function sendQueuedNow(
  client: DaemonClient,
  agent: AgentId,
): Promise<PromptDelivery> {
  const outcome = await client.request({ type: "send_queued_now", agent });
  return expectOutput(outcome, "prompt_delivery", "send_queued_now").delivery;
}
