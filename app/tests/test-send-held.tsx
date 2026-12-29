import { Text, View, mount, signal } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent, AgentStatus, Command } from "../src/generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT, WorkspaceScreen } from "../src/features/workspace";
import { Button } from "../src/ui";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

const agent = (name: string, status: AgentStatus): Agent => ({
  ...SAMPLE_AGENTS.find((one) => one.name === name)!,
  status,
});

const AGENTS = [
  agent("coordinator", { type: "idle" }),
  agent("backend", { type: "asleep" } as AgentStatus),
  agent("frontend", { type: "idle" }),
];

/** The workspace over a daemon that leaves every send unanswered until the test says. */
function Harness() {
  const sent = signal<readonly string[]>([]);
  const fake = createFakeWorkspaceClient((command: Command) => {
    if (command.type === "list_agents") {
      return { type: "agents", agents: AGENTS };
    }
    if (command.type === "send_input" || command.type === "send_to_coordinator") {
      const to = command.type === "send_input"
        ? AGENTS.find((one) => one.id === command.agent)!.name
        : "feed";
      sent.set([...sent(), `${to}=${command.text.replaceAll("\n", "/")}`]);
      return { hold: true };
    }
    return null;
  });
  return (
    <View class="flex-1 bg-background">
      <View class="flex-row gap-2 flex-none">
        <Button
          testID="send-held-ok"
          label="Deliver"
          onPress={() => fake.release({ type: "prompt_delivery", delivery: { type: "sent" } })}
        />
        <Button
          testID="send-held-fail"
          label="Refuse"
          onPress={() => fake.release({ failure: "the agent did not start" })}
        />
      </View>
      <Text testID="send-held-sent" class="text-[11px] text-fg-3 flex-none">
        {`sent:${sent().join(",")}`}
      </Text>
      <If when={fake.ready()}>
        <WorkspaceScreen project={SAMPLE_WORKSPACE_PROJECT} client={fake.client} onBack={() => undefined} />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
