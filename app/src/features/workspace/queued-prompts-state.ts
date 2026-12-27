import { cleanup, computed, effect, signal } from "nsh";
import {
  clearPromptQueue,
  errorMessage,
  listQueuedPrompts,
  removeQueuedPrompt,
  sendQueuedNow,
  updateQueuedPrompt,
  type DaemonClient,
} from "../../api";
import type {
  AgentId,
  Event,
  PromptDelivery,
  QueuedPromptDto,
  QueuedPromptId,
} from "../../generated";

export type QueuedPromptsOptions = {
  readonly client: () => DaemonClient | undefined;
  readonly agent: () => AgentId | null;
};

/**
 * Messages the daemon holds for an agent's running turn: loaded once, then kept current by
 * `prompt_queue_changed`. Edits go to the daemon; the event brings the new list back.
 */
export function createQueuedPrompts(options: QueuedPromptsOptions) {
  /** Last list the daemon sent, tagged with its agent so a switch never shows stale items. */
  const loaded = signal<{ agent: AgentId; list: readonly QueuedPromptDto[] } | null>(null);
  const items = computed<readonly QueuedPromptDto[]>(() => {
    const current = loaded();
    return current != null && current.agent === options.agent() ? current.list : [];
  });
  const editingId = signal<QueuedPromptId | null>(null);
  const editText = signal("");
  const error = signal<string | null>(null);
  let generation = 0;

  // By value: the caller reads the id off an agent that is a new object after every save.
  const shownAgent = computed(() => options.agent());

  effect(() => {
    const client = options.client();
    const agent = shownAgent();
    generation += 1;
    const gen = generation;
    if (client == null || agent == null) {
      return;
    }
    void listQueuedPrompts(client, agent)
      .then((list) => {
        if (gen === generation) {
          loaded.set({ agent, list });
        }
      })
      .catch(() => undefined);
    const unsubscribe = client.subscribe((event: Event) => {
      if (event.type === "prompt_queue_changed" && event.agent === agent) {
        loaded.set({ agent, list: event.prompts });
      }
    });
    cleanup(unsubscribe);
  });

  async function run<T>(action: (client: DaemonClient) => Promise<T>): Promise<T | null> {
    const client = options.client();
    if (client == null) {
      return null;
    }
    error.set(null);
    try {
      return await action(client);
    } catch (err) {
      error.set(errorMessage(err));
      return null;
    }
  }

  function startEdit(item: QueuedPromptDto): void {
    editingId.set(item.id);
    editText.set(item.text);
  }

  function cancelEdit(): void {
    editingId.set(null);
  }

  async function saveEdit(): Promise<void> {
    const id = editingId();
    if (id == null) {
      return;
    }
    const saved = await run((client) => updateQueuedPrompt(client, id, editText()));
    if (saved != null) {
      editingId.set(null);
    }
  }

  async function remove(id: QueuedPromptId): Promise<void> {
    await run((client) => removeQueuedPrompt(client, id));
  }

  async function clear(): Promise<void> {
    const agent = options.agent();
    if (agent != null) {
      await run((client) => clearPromptQueue(client, agent));
    }
  }

  async function sendNow(): Promise<PromptDelivery | null> {
    const agent = options.agent();
    return agent == null ? null : run((client) => sendQueuedNow(client, agent));
  }

  return {
    items,
    editingId,
    editText,
    error,
    startEdit,
    cancelEdit,
    saveEdit,
    remove,
    clear,
    sendNow,
  };
}

export type QueuedPromptsState = ReturnType<typeof createQueuedPrompts>;
