import { signal } from "nsh";
import type { DaemonClient } from "../../api";
import type { Agent, ProjectId, PromptDelivery } from "../../generated";
import { createAttachmentDraft, type AttachmentDraft } from "./composer-attachments";
import { DELIVERY_NOTE_MS, deliveryNote } from "./delivery-note";

/**
 * What the message field of one conversation holds. It outlives the screens that show it, so
 * that a send that is still on its way, or failed, stays with the agent it was meant for.
 */
export function createConversation() {
  const delivery = signal<string | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  return {
    draft: signal(""),
    /** The note shown while a message is on its way; `null` when nothing is being sent. */
    sending: signal<string | null>(null),
    /** Why the last send failed. */
    error: signal<string | null>(null),
    /** "Queued · …" and the like, for a few seconds after a send. */
    delivery,
    attachments: createAttachmentDraft() as AttachmentDraft,
    showDelivery(result: PromptDelivery | void | null, target: string): void {
      clearTimeout(timer);
      delivery.set(deliveryNote(result ?? null, target));
      timer = setTimeout(() => delivery.set(null), DELIVERY_NOTE_MS);
    },
  };
}

export type Conversation = ReturnType<typeof createConversation>;

const noClient = {};
const conversations = new WeakMap<object, Map<string, Conversation>>();

function conversationAt(client: DaemonClient | undefined, key: string): Conversation {
  const owner = client ?? noClient;
  const known = conversations.get(owner) ?? new Map<string, Conversation>();
  conversations.set(owner, known);
  const found = known.get(key) ?? createConversation();
  known.set(key, found);
  return found;
}

/** The Feed's conversation, also before its coordinator exists. */
export function coordinatorConversation(
  client: DaemonClient | undefined,
  project: ProjectId,
): Conversation {
  return conversationAt(client, `coordinator:${project}`);
}

/** An agent's chat; the coordinator's is the one of the Feed. */
export function agentConversation(client: DaemonClient | undefined, agent: Agent): Conversation {
  return agent.kind === "coordinator"
    ? coordinatorConversation(client, agent.project_id)
    : conversationAt(client, agent.id);
}
