import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import { sampleAgent } from "../../api/sample-agent";
import type { Agent, ContextUsage, ModelOption } from "../../generated";
import { createToolingFake } from "../tooling/tooling-fake";
import { AgentChatComposer } from "./agent-chat-composer";
import { ComposerToolbar } from "./composer-toolbar";

export type ModelChipsHarnessMode = "normal" | "warn" | "danger" | "unknown" | "reject" | "long";

const MODELS: ModelOption[] = [
  { id: "opus", display_name: "Opus 5.5", reasoning_efforts: ["low", "medium", "high"], context_window: 400_000 },
  { id: "sonnet", display_name: "Sonnet 5.5", reasoning_efforts: ["low", "high"] },
  { id: "haiku", display_name: "Haiku 5.5", reasoning_efforts: [] },
];

/** Claude-sized catalogue: more rows than fit in a short window. */
const LONG_MODELS: ModelOption[] = Array.from({ length: 13 }, (_, index) => ({
  id: `model-${index + 1}`,
  display_name: `Claude model ${index + 1}`,
  reasoning_efforts: ["low", "high"],
}));

const CONTEXT: Record<ModelChipsHarnessMode, ContextUsage | undefined> = {
  normal: { used_tokens: 144_000, window_tokens: 400_000 },
  warn: { used_tokens: 336_000, window_tokens: 400_000 },
  danger: { used_tokens: 388_000, window_tokens: 400_000 },
  unknown: undefined,
  reject: { used_tokens: 144_000, window_tokens: 400_000 },
  long: { used_tokens: 144_000, window_tokens: 400_000 },
};

/**
 * Composer toolbar over a fake daemon: lists the provider's models, applies `set_agent_model`
 * (or rejects it in `reject` mode) and echoes the saved agent back like the daemon would.
 */
export function mountModelChipsHarness(mode: ModelChipsHarnessMode): void {
  function Harness() {
    const agent = signal<Agent>(
      sampleAgent({
        model: { provider: "claude", model: mode === "long" ? "model-1" : "opus", reasoning_effort: "high" },
        context_usage: CONTEXT[mode],
        status: { type: "idle" },
      }),
    );
    const fake = createToolingFake("model-chips-harness", (command) => {
      if (command.type === "list_models") {
        return { type: "models", provider: "claude", models: mode === "long" ? LONG_MODELS : MODELS, source: "discovered" };
      }
      if (command.type === "set_agent_model") {
        if (mode === "reject") {
          return { fail: "this provider cannot switch models live" };
        }
        agent.set({
          ...agent(),
          model: {
            provider: "claude",
            model: command.model,
            ...(command.reasoning_effort != null ? { reasoning_effort: command.reasoning_effort } : {}),
          },
        });
        return { type: "agent", agent: agent() };
      }
      return { type: "done" };
    });
    return (
      <View class="flex-1 bg-background justify-end px-5 py-3">
        <If when={fake.ready()}>
          <AgentChatComposer
            agent={agent()}
            client={fake.client}
            draft=""
            onDraft={() => undefined}
            onSend={() => undefined}
            toolbar={
              <ComposerToolbar
                agent={agent()}
                client={fake.client}
                providers={[
                  { id: "claude", display_name: "Claude", supports_mcp: true, availability: "available" },
                ]}
              />
            }
          />
        </If>
        <View class="h-px overflow-hidden">
          <Text testID="model-chips-log" class="text-[1px]">
            {fake.commandLog() === "" ? "no-command" : fake.commandLog()}
          </Text>
        </View>
      </View>
    );
  }
  mount(() => (
    <Window id="main">
      <Harness />
    </Window>
  ));
}
