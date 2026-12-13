import { Text, View, signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import type {
  Agent,
  PermissionMode,
  PermissionRequest,
  ProviderInfo,
} from "../../generated";
import {
  createPermissionModeChange,
  PermissionBar,
  PermissionModeSelect,
  pendingForAgent,
  type AnswerPermissionFn,
} from "../permissions";
import { Badge, Button, EmptyState, ProviderModelChip, TextInput, displayNameOf } from "../../ui";
import { ActivityStream } from "./activity-stream";
import { agentActionFlags, isTerminalAgentStatus } from "./agent-actions";
import { mapAgentStatus } from "./agent-status";

export type AgentDetailProps = {
  readonly agent: Agent | null;
  readonly client?: DaemonClient;
  readonly busy?: boolean;
  readonly error?: string | null;
  readonly pending?: readonly PermissionRequest[];
  readonly answeringId?: string | null;
  readonly answerError?: string | null;
  readonly onPause?: (agent: Agent) => void | Promise<void>;
  readonly onResume?: (agent: Agent) => void | Promise<void>;
  readonly onStop?: (agent: Agent) => void | Promise<void>;
  readonly onSend?: (agent: Agent, text: string) => void | Promise<void>;
  readonly onAnswerPermission?: AnswerPermissionFn;
  readonly onTurnFinished?: () => void;
  readonly providers?: readonly ProviderInfo[];
};

/**
 * Agent header, activity stream, Pause / Resume / Stop, and Send input.
 */
export function AgentDetail(props: AgentDetailProps) {
  const draft = signal("");
  const localError = signal<string | null>(null);
  const modeChange = createPermissionModeChange();

  function changeMode(agent: Agent, mode: PermissionMode): void {
    if (props.client != null) {
      void modeChange.apply(props.client, agent, mode);
    }
  }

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
      localError.set(errorMessage(err));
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
      localError.set(errorMessage(err));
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
          <View class="flex-1 min-h-0">
            <View class="px-5 py-3 border-b border-border gap-2 flex-none">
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
                <If when={!isTerminalAgentStatus(agentSig().status)}>
                  <PermissionModeSelect
                    testID="agent-permission-mode"
                    value={agentSig().permission_mode}
                    onChange={(mode) => changeMode(agentSig(), mode)}
                    disabled={props.busy === true || props.client == null}
                    busy={modeChange.busy()}
                    error={modeChange.error()}
                  />
                </If>
                <Button
                  icon="pause"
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
                  icon="activity"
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
                  icon="square"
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
                <ProviderModelChip
                  testID="workspace-detail-model"
                  provider={agentSig().model.provider}
                  displayName={displayNameOf(
                    agentSig().model.provider,
                    props.providers ?? [],
                  )}
                  model={agentSig().model.model}
                />
              </View>
            </View>

            <If
              when={props.client}
              else={<View class="flex-1 min-h-0" />}
            >
              {(clientSig) => (
                <ActivityStream
                  agentId={agentSig().id}
                  client={clientSig()}
                  onTurnFinished={props.onTurnFinished}
                />
              )}
            </If>

            <If when={(localError() ?? props.error ?? null) != null && (localError() ?? props.error ?? "") !== ""}>
              <Text
                testID="workspace-detail-error"
                class="px-5 pb-2 text-[13px] text-destructive flex-none"
              >
                {localError() ?? props.error}
              </Text>
            </If>

            <View class="px-5 py-3 border-t border-border flex-none gap-2">
              <AgentPermissionSlot
                agent={agentSig()}
                pending={props.pending ?? []}
                answeringId={props.answeringId}
                answerError={props.answerError}
                onAnswer={props.onAnswerPermission}
              />
              <View class="flex-row items-center gap-2">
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
          </View>
        )}
      </If>
    </View>
  );
}

function AgentPermissionSlot(props: {
  readonly agent: Agent;
  readonly pending: readonly PermissionRequest[];
  readonly answeringId?: string | null;
  readonly answerError?: string | null;
  readonly onAnswer?: AnswerPermissionFn;
}) {
  const forAgent = () => pendingForAgent(props.pending, props.agent.id);
  const first = () => forAgent()[0];
  return (
    <If when={first()}>
      {(request) => (
        <PermissionBar
          request={request()}
          agentName={props.agent.name}
          position={1}
          total={forAgent().length}
          answering={props.answeringId === request().id}
          error={
            props.answeringId === request().id ? props.answerError : null
          }
          onAnswer={(optionId) => props.onAnswer?.(request(), optionId)}
        />
      )}
    </If>
  );
}
