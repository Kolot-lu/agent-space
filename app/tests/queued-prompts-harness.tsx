import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { Command, QueuedPromptDto } from "../src/generated";
import { SAMPLE_AGENTS } from "../src/features/workspace";
import { AgentChatComposer } from "../src/features/workspace/agent-chat-composer";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

const AGENT = SAMPLE_AGENTS[0]!;
const QUEUED_AT = Date.UTC(2026, 11, 25, 10, 0);

function sampleQueue(): QueuedPromptDto[] {
  return [
    {
      id: "00000000-0000-4000-8000-0000000000a1",
      agent: AGENT.id,
      text: "Also cover the empty-state copy in the settings page.",
      attachments: [],
      created_at: QUEUED_AT,
    },
    {
      id: "00000000-0000-4000-8000-0000000000a2",
      agent: AGENT.id,
      text: "Use the shared Button instead of the inline one.",
      attachments: ["00000000-0000-4000-8000-0000000000b1"],
      created_at: QUEUED_AT + 1000,
    },
  ];
}

/**
 * Agent chat composer over a fake daemon holding two queued messages. `working` shows the turn
 * running (Stop + Send); idle is the state after Stop, with "Send now" on the strip.
 */
export function mountQueuedPrompts(working: boolean): void {
  let queue = sampleQueue();
  const last = signal("");
  const fake = createFakeWorkspaceClient((command: Command) => {
    const output = answer(command);
    if (output != null) {
      last.set(command.type);
    }
    return output;
  });

  function changed(): void {
    const prompts = [...queue];
    queueMicrotask(() =>
      fake.client.inject({ type: "prompt_queue_changed", agent: AGENT.id, prompts }),
    );
  }

  function answer(command: Command): object | null {
    switch (command.type) {
      case "list_queued_prompts":
        return { type: "queued_prompts", prompts: queue };
      case "update_queued_prompt": {
        queue = queue.map((item) =>
          item.id === command.prompt ? { ...item, text: command.text } : item,
        );
        changed();
        const prompt = queue.find((item) => item.id === command.prompt);
        return { type: "queued_prompt", prompt };
      }
      case "remove_queued_prompt":
        queue = queue.filter((item) => item.id !== command.prompt);
        changed();
        return { type: "done" };
      case "clear_prompt_queue":
      case "send_queued_now":
        queue = [];
        changed();
        return command.type === "send_queued_now"
          ? { type: "prompt_delivery", delivery: { type: "sent" } }
          : { type: "done" };
      default:
        return null;
    }
  }

  const draft = signal("");
  mount(() => (
    <Window id="main">
      <View testID="queued-harness" class="flex-1 bg-background justify-end px-5 py-3">
        <If when={fake.ready()}>
          <AgentChatComposer
            agent={AGENT}
            client={fake.client}
            draft={draft()}
            onDraft={(value) => draft.set(value)}
            onSend={async () => {
              draft.set("");
              return { type: "queued_for_turn", prompt: "p3", position: 3 };
            }}
            working={working}
            onStop={() => undefined}
          />
        </If>
        <Text testID="queued-harness-last" class="text-[11px] text-fg-3">
          {`last:${last()}`}
        </Text>
      </View>
    </Window>
  ));
}
