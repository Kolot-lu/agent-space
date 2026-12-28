import { Text, View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent, AgentStatus, Command } from "../src/generated";
import { SAMPLE_AGENTS, SAMPLE_WORKSPACE_PROJECT } from "../src/features/workspace";
import { FeedScreen } from "../src/features/workspace/feed/feed-screen";
import { Button } from "../src/ui";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

const SAMPLE = SAMPLE_AGENTS.find((agent) => agent.name === "coordinator")!;

/** The Feed of a paused coordinator over a fake daemon; shows what was asked of it. */
function Harness() {
  const agent = signal<Agent>({ ...SAMPLE, status: { type: "paused" } });
  const sent = signal<readonly string[]>([]);
  const offline = signal<string | null>(null);

  const fake = createFakeWorkspaceClient((command: Command) => {
    if (command.type === "resume_agent") {
      sent.set([...sent(), command.type]);
      // The daemon reports the new status as an event; the harness applies it itself.
      const started: Agent = { ...untracked(() => agent()), status: { type: "running" } };
      agent.set(started);
      return { type: "agent", agent: started };
    }
    return null;
  });
  const become = (status: AgentStatus) => agent.set({ ...agent(), status });

  return (
    <View class="flex-1 bg-background">
      <View class="flex-row gap-2 flex-none">
        <Button testID="feed-harness-stop" label="Stop" onPress={() => become({ type: "stopped" })} />
        <Button
          testID="feed-harness-fail"
          label="Fail"
          onPress={() => become({ type: "failed", reason: "the provider did not answer" })}
        />
        <Button testID="feed-harness-offline" label="Go offline" onPress={() => offline.set("Sending is off.")} />
      </View>
      <Text testID="feed-harness-sent" class="text-[11px] text-fg-3 flex-none">
        {`sent:${sent().join(",")}`}
      </Text>
      <If when={fake.ready()}>
        <FeedScreen
          project={SAMPLE_WORKSPACE_PROJECT}
          client={fake.client}
          coordinator={agent()}
          agents={[agent()]}
          offline={offline()}
          pending={[]}
          onSend={(text) => sent.set([...sent(), `message:${text}`])}
        />
      </If>
    </View>
  );
}

mount(() => (
  <Window id="main">
    <Harness />
  </Window>
));
