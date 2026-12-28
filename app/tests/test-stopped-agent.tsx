import { Text, View, mount, signal, untracked } from "nsh";
import { Window } from "nsh/desktop";
import type { Agent, AgentStatus, Command } from "../src/generated";
import { AgentDetail, SAMPLE_AGENTS } from "../src/features/workspace";
import { controlAgent, sendToAgent } from "../src/features/workspace/workspace-actions";
import { Button } from "../src/ui";
import { createFakeWorkspaceClient } from "./fake-workspace-client";

const SAMPLE = SAMPLE_AGENTS.find((agent) => agent.name === "backend")!;

/**
 * The window of a stopped or failed agent over a fake daemon. Shows the commands sent and
 * can make the next start fail.
 */
function Harness() {
  const agent = signal<Agent>({ ...SAMPLE, status: { type: "stopped" } });
  const agents = signal<Agent[] | null>([untracked(() => agent())]);
  const sent = signal<readonly string[]>([]);
  const failStart = signal(false);
  const busy = signal(false);
  const offline = signal<string | null>(null);
  const error = signal<string | null>(null);

  const fake = createFakeWorkspaceClient((command: Command) => {
    sent.set([...sent(), command.type === "send_input" ? `send_input:${command.text}` : command.type]);
    if (command.type === "resume_agent") {
      const started: Agent = { ...agent(), status: { type: "idle" } };
      agent.set(started);
      return { type: "agent", agent: started };
    }
    if (command.type === "send_input") {
      return { type: "prompt_delivery", delivery: { type: "sent" } };
    }
    return null;
  });
  const flags = {
    busy,
    error,
    agents,
    answeringId: signal<string | null>(null),
    answerError: signal<string | null>(null),
  };

  function become(status: AgentStatus): void {
    agent.set({ ...agent(), status });
  }

  return (
    <View testID="stopped-harness" class="flex-1 bg-background">
      <View class="flex-row gap-2 flex-none">
        <Button testID="stopped-harness-fail" label="Next start fails" onPress={() => failStart.set(true)} />
        <Button testID="stopped-harness-resave" label="Save agent again" onPress={() => agent.set({ ...agent() })} />
        <Button
          testID="stopped-harness-crash"
          label="Fail agent"
          onPress={() => become({ type: "failed", reason: "the provider did not answer" })}
        />
        <Button testID="stopped-harness-pause" label="Pause agent" onPress={() => become({ type: "paused" })} />
        <Button testID="stopped-harness-offline" label="Go offline" onPress={() => offline.set("Sending is off.")} />
      </View>
      <Text testID="stopped-harness-sent" class="text-[11px] text-fg-3 flex-none">
        {`sent:${sent().join(",")}`}
      </Text>
      <If when={fake.ready()}>
        <AgentDetail
          agent={agent()}
          client={fake.client}
          busy={busy()}
          offline={offline()}
          onResume={async (target) => {
            if (failStart()) {
              failStart.set(false);
              throw new Error("no worktree for this agent");
            }
            await controlAgent(fake.client, flags, target, "resume");
          }}
          onSend={(target, text, attachments) =>
            sendToAgent(fake.client, flags, target, text, attachments)
          }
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
