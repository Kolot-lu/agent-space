import { Text, View, effect, signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import type {
  Agent,
  LimitState,
  PermissionMode,
  PermissionRequest,
  ProviderInfo,
} from "../../generated";
import {
  AgentCommandLine,
  agentCommandHintFor,
  type CommandsStore,
} from "../commands";
import {
  createPermissionModeChange,
  PermissionModeSelect,
  type AnswerPermissionFn,
} from "../permissions";
import { createModelCatalog, modelLabel } from "../settings/model-catalog";
import {
  Badge,
  Composer,
  EmptyState,
  ProviderModelChip,
  displayNameOf,
} from "../../ui";
import { ActivityStream } from "./activity-stream";
import { AgentDetailPermission } from "./agent-detail-permission";
import { AgentDetailActions } from "./agent-detail-actions";
import { AgentLimitBanner } from "./agent-limit-banner";
import { AgentLimitPill } from "./agent-limit-pill";
import { agentActionFlags, isTerminalAgentStatus } from "./agent-actions";
import { mapAgentStatus } from "./agent-status";
import { isWaitingLimit, limitForAgentView } from "./limit-copy";

export type AgentDetailProps = {
  readonly agent: Agent | null;
  readonly client?: DaemonClient;
  readonly busy?: boolean;
  readonly error?: string | null;
  readonly pending?: readonly PermissionRequest[];
  readonly answeringId?: string | null;
  readonly answerError?: string | null;
  readonly commandsStore?: CommandsStore;
  readonly onSelectCommands?: () => void;
  readonly onPause?: (agent: Agent) => void | Promise<void>;
  readonly onResume?: (agent: Agent) => void | Promise<void>;
  readonly onStop?: (agent: Agent) => void | Promise<void>;
  readonly onSend?: (agent: Agent, text: string) => void | Promise<void>;
  readonly onAnswerPermission?: AnswerPermissionFn;
  readonly onTurnFinished?: () => void;
  readonly providers?: readonly ProviderInfo[];
  /** Active provider limits from `list_limits`. */
  readonly limits?: readonly LimitState[];
  /** Clock for relative "in N min" text (minute tick). */
  readonly nowMs?: number;
};

/**
 * Agent header, activity stream, Pause / Resume / Stop, and Send input.
 */
export function AgentDetail(props: AgentDetailProps) {
  const draft = signal("");
  const localError = signal<string | null>(null);
  const modeChange = createPermissionModeChange();
  const catalog = props.client != null ? createModelCatalog(props.client) : null;

  effect(() => {
    const agent = props.agent;
    if (agent == null || catalog == null) {
      return;
    }
    void catalog.loadModels(agent.model.provider).catch(() => undefined);
  });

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
        {(agentSig) => {
          const commandHint = () => {
            const runs = props.commandsStore?.runs() ?? null;
            if (runs == null) {
              return null;
            }
            return agentCommandHintFor(runs, agentSig().id);
          };
          const providerLabel = () =>
            displayNameOf(agentSig().model.provider, props.providers ?? []);
          const activeLimit = () =>
            limitForAgentView(
              props.limits ?? [],
              agentSig().id,
              agentSig().status,
              providerLabel(),
              props.nowMs ?? Date.now(),
            );
          const showLimit = () =>
            isWaitingLimit(agentSig().status) && activeLimit() != null;
          return (
          <View class="flex-1 min-h-0">
            <View class="px-5 py-3 border-b border-border gap-2 flex-none">
              <View class="flex-row items-center gap-2 flex-wrap">
                <Text
                  testID="workspace-detail-name"
                  class="text-[15px] leading-[20px] font-semibold text-foreground"
                >
                  {agentSig().name}
                </Text>
                <If
                  when={showLimit()}
                  else={
                    <Badge
                      testID="workspace-detail-status"
                      status={mapAgentStatus(agentSig().status).kind}
                      label={mapAgentStatus(agentSig().status).label}
                    />
                  }
                >
                  <AgentLimitPill
                    limit={activeLimit()!}
                    nowMs={props.nowMs}
                  />
                </If>
                <If when={commandHint()}>
                  {(hint) => (
                    <AgentCommandLine
                      testID="workspace-detail-waiting"
                      hint={hint()}
                      onPress={props.onSelectCommands}
                      class="max-w-[420px]"
                    />
                  )}
                </If>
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
                <AgentDetailActions
                  agent={agentSig()}
                  busy={props.busy}
                  onPause={props.onPause}
                  onResume={props.onResume}
                  onStop={props.onStop}
                  runAction={runAction}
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
                  displayName={providerLabel()}
                  model={modelLabel(
                    agentSig().model.model,
                    catalog?.modelsFor(agentSig().model.provider) ?? null,
                  )}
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
                  pending={props.pending}
                  providerName={providerLabel()}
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
              <If when={showLimit() && props.client != null}>
                <AgentLimitBanner
                  agent={agentSig()}
                  limit={activeLimit()!}
                  client={props.client!}
                  nowMs={props.nowMs}
                  disabled={props.busy === true}
                />
              </If>
              <AgentDetailPermission
                agent={agentSig()}
                pending={props.pending ?? []}
                answeringId={props.answeringId}
                answerError={props.answerError}
                onAnswer={props.onAnswerPermission}
              />
              <Composer
                testID="workspace-send-input"
                sendTestID="workspace-send"
                stopTestID="workspace-composer-stop"
                value={draft()}
                onChange={(value) => draft.set(value)}
                onSend={() => void submitSend(agentSig())}
                placeholder="Message the agent"
                accessibilityLabel="Message the agent"
                targetName={agentSig().name}
                disabled={!agentActionFlags(agentSig().status).canSend}
                sending={
                  props.busy === true &&
                  agentActionFlags(agentSig().status).canSend
                }
                working={
                  agentActionFlags(agentSig().status).canPause &&
                  props.onPause != null
                }
                onStop={
                  props.onPause != null
                    ? () => void runAction(props.onPause, agentSig())
                    : undefined
                }
              />
            </View>
          </View>
          );
        }}
      </If>
    </View>
  );
}
