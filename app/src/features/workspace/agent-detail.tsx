import { Text, View, signal } from "nsh";
import type { Agent } from "../../generated";
import { Badge, Button, EmptyState, TextInput } from "../../ui";
import { agentActionFlags } from "./agent-actions";
import { mapAgentStatus } from "./agent-status";

export type AgentDetailProps = {
  readonly agent: Agent | null;
  readonly busy?: boolean;
  readonly error?: string | null;
  readonly onPause?: (agent: Agent) => void | Promise<void>;
  readonly onResume?: (agent: Agent) => void | Promise<void>;
  readonly onStop?: (agent: Agent) => void | Promise<void>;
  readonly onSend?: (agent: Agent, text: string) => void | Promise<void>;
};

/**
 * Agent header, Pause / Resume / Stop, and Send input.
 */
export function AgentDetail(props: AgentDetailProps) {
  const draft = signal("");
  const localError = signal<string | null>(null);

  async function runAction(
    action: ((agent: Agent) => void | Promise<void>) | undefined,
    agent: Agent,
  ): Promise<void> {
    if (action == null) {
      return;
    }
    localError.set(null);
    try {
      await action(agent);
    } catch (err) {
      localError.set(err instanceof Error ? err.message : String(err));
    }
  }

  async function submitSend(agent: Agent): Promise<void> {
    const text = draft().trim();
    if (text === "") {
      localError.set("Enter a message to send.");
      return;
    }
    if (props.onSend == null) {
      return;
    }
    localError.set(null);
    try {
      await props.onSend(agent, text);
      draft.set("");
    } catch (err) {
      localError.set(err instanceof Error ? err.message : String(err));
    }
  }

  return (
    <View testID="workspace-detail" class="flex-1 bg-background min-w-0">
      <If
        when={props.agent}
        else={
          <EmptyState
            testID="workspace-detail-empty"
            title="Select an agent"
            description="Pick an agent from the sidebar to pause, resume, stop, or send input."
          />
        }
      >
        {(agentSig) => (
          <View class="flex-1">
            <View class="px-5 py-3 border-b border-border gap-2">
              <View class="flex-row items-center gap-2 flex-wrap">
                <Text
                  testID="workspace-detail-name"
                  class="text-[15px] leading-[20px] font-semibold text-foreground"
                >
                  {agentSig().name}
                </Text>
                <Badge
                  testID="workspace-detail-status"
                  status={mapAgentStatus(agentSig().status).kind}
                  label={mapAgentStatus(agentSig().status).label}
                />
                <View class="flex-1" />
                <Button
                  label="Pause"
                  size="sm"
                  testID="workspace-pause"
                  disabled={
                    !agentActionFlags(agentSig().status).canPause ||
                    props.busy === true
                  }
                  busy={
                    props.busy === true &&
                    agentActionFlags(agentSig().status).canPause
                  }
                  onPress={() => void runAction(props.onPause, agentSig())}
                />
                <Button
                  label="Resume"
                  size="sm"
                  testID="workspace-resume"
                  disabled={
                    !agentActionFlags(agentSig().status).canResume ||
                    props.busy === true
                  }
                  busy={
                    props.busy === true &&
                    agentActionFlags(agentSig().status).canResume
                  }
                  onPress={() => void runAction(props.onResume, agentSig())}
                />
                <Button
                  label="Stop"
                  size="sm"
                  variant="dangerOutline"
                  testID="workspace-stop"
                  disabled={
                    !agentActionFlags(agentSig().status).canStop ||
                    props.busy === true
                  }
                  busy={
                    props.busy === true &&
                    agentActionFlags(agentSig().status).canStop
                  }
                  onPress={() => void runAction(props.onStop, agentSig())}
                />
              </View>
              <View class="flex-row items-center gap-2 flex-wrap">
                <Text
                  testID="workspace-detail-role"
                  class="text-[12px] leading-[16px] text-muted-foreground"
                >
                  {agentSig().role}
                </Text>
                <Text class="text-[12px] text-fg-3">·</Text>
                <Text
                  testID="workspace-detail-model"
                  class="text-[12px] leading-[16px] text-muted-foreground"
                >
                  {agentSig().model.provider} · {agentSig().model.model}
                </Text>
              </View>
            </View>

            <View class="flex-1" />

            <If when={(localError() ?? props.error ?? null) != null && (localError() ?? props.error ?? "") !== ""}>
              <Text
                testID="workspace-detail-error"
                class="px-5 pb-2 text-[13px] text-destructive"
              >
                {localError() ?? props.error}
              </Text>
            </If>

            <View class="flex-row items-center gap-2 px-5 py-3 border-t border-border">
              <TextInput
                testID="workspace-send-input"
                value={draft()}
                onChange={(value) => draft.set(value)}
                onSubmit={() => void submitSend(agentSig())}
                placeholder="Message the agent"
                accessibilityLabel="Message the agent"
                returnKeyType="send"
                disabled={
                  !agentActionFlags(agentSig().status).canSend ||
                  props.busy === true
                }
                class="flex-1 min-w-0"
              />
              <Button
                label="Send"
                variant="primary"
                testID="workspace-send"
                disabled={
                  !agentActionFlags(agentSig().status).canSend ||
                  props.busy === true
                }
                busy={
                  props.busy === true &&
                  agentActionFlags(agentSig().status).canSend
                }
                onPress={() => void submitSend(agentSig())}
              />
            </View>
          </View>
        )}
      </If>
    </View>
  );
}
