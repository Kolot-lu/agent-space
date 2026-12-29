import { Text, View, effect, signal, computed } from "nsh";
import { errorMessage } from "../../api";
import type {
  Agent,
  AgentId,
  AttachmentId,
  PromptDelivery,
} from "../../generated";
import { agentCommandHintFor } from "../commands";
import { agentSessionFacts } from "../sessions";
import { createModelCatalog, modelLabel } from "../settings/model-catalog";
import { EmptyState, displayNameOf } from "../../ui";
import { ActivityStream } from "./activity-stream";
import { AgentChatComposer } from "./agent-chat-composer";
import { AgentDetailHeader } from "./agent-detail-header";
import { ChatDropHost } from "./chat-drop-host";
import { ComposerToolbar } from "./composer-toolbar";
import type { AgentDetailProps } from "./agent-detail-props";
import { AgentOpenQuestion } from "./agent-open-question";
import { createAgentQuestions } from "./agent-question";
import { AgentDetailPermission } from "./agent-detail-permission";
import { AgentLimitBanner } from "./agent-limit-banner";
import { AgentSidePanel } from "./agent-side-panel";
import { agentActionFlags, isTerminalAgentStatus } from "./agent-actions";
import { agentConversation } from "./conversation";
import { PAUSED_PLACEHOLDER, showsStoppedBar, StoppedAgentBar } from "./stopped-agent-bar";
import { isWaitingLimit, limitForAgentView } from "./limit-copy";

export type { AgentDetailProps } from "./agent-detail-props";

/**
 * Agent header, activity stream, Pause / Resume / Stop, and Send input.
 */
export function AgentDetail(props: AgentDetailProps) {
  const localError = signal<string | null>(null);
  /** The message that waits until the user agrees to start its stopped agent. */
  const asking = signal<{ readonly agentId: AgentId; readonly go: () => void } | null>(null);
  let dropPaths: ((paths: readonly string[]) => Promise<void>) | null = null;
  const catalog = props.client != null ? createModelCatalog(() => props.client!) : null;
  const asked = createAgentQuestions({
    client: () => props.client,
    agent: () => props.agent,
  });

  // The provider only: a failed load must not be asked again on every save of the agent.
  const provider = computed(() => props.agent?.model.provider ?? null);
  effect(() => {
    const id = provider();
    if (id != null && catalog != null) {
      void catalog.loadModels(id).catch(() => undefined);
    }
  });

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

  async function submitSend(
    agent: Agent,
    text: string,
    attachments: readonly AttachmentId[],
  ): Promise<PromptDelivery | void> {
    const trimmed = text.trim();
    if (trimmed === "" && attachments.length === 0) {
      localError.set("Enter a message to send.");
      return;
    }
    if (props.onSend == null) {
      return;
    }
    localError.set(null);
    if (isTerminalAgentStatus(agent.status)) {
      await props.onResume?.(agent);
    }
    return props.onSend(agent, trimmed, attachments);
  }

  /** A stopped agent is started for a message only after the user agrees. */
  function confirmStart(agent: Agent): Promise<void> | void {
    if (!isTerminalAgentStatus(agent.status) || props.onResume == null) {
      return;
    }
    // Cancel or an edit drops the question; this send then never happens.
    return new Promise<void>((go) => asking.set({ agentId: agent.id, go })).then(() =>
      asking.set(null),
    );
  }

  return (
    <View testID="workspace-detail" class="flex-1 flex-row bg-background min-w-0 relative">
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
          const conversation = () => agentConversation(props.client, agentSig());
          const sendError = () => conversation().error() ?? localError() ?? props.error ?? "";
          const commandHint = () => {
            const runs = props.commandsStore?.runs() ?? null;
            if (runs == null) {
              return null;
            }
            return agentCommandHintFor(runs, agentSig().id, {
              runningLight: props.commandsStore?.runningLight(),
            });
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
          const modelText = () =>
            modelLabel(
              agentSig().model.model,
              catalog?.modelsFor(agentSig().model.provider) ?? null,
            );
          const showLimit = () =>
            isWaitingLimit(agentSig().status) && activeLimit() != null;
          return (
          <View class="flex-1 flex-row min-w-0 min-h-0">
          <ChatDropHost
            enabled={props.client != null}
            targetName={agentSig().name}
            onDropPaths={(paths) => {
              void dropPaths?.(paths);
            }}
            previewDrop={props.previewDrop}
          >
            <AgentDetailHeader
              agent={agentSig()}
              busy={props.busy}
              facts={props.factsFor?.(agentSig().id)}
              showLimit={showLimit()}
              waitLabel={asked.waitLabel()}
              limit={activeLimit()}
              nowMs={props.nowMs}
              commandHint={commandHint()}
              onSelectCommands={props.onSelectCommands}
              providerLabel={providerLabel()}
              modelLabel={modelText()}
              onPause={props.onPause}
              onResume={props.onResume}
              onStop={props.onStop}
              onRemove={props.onRemove}
              onSession={props.onSession}
              session={agentSessionFacts(props.sessions, agentSig().id)}
              runAction={runAction}
            />

            <AgentOpenQuestion
              question={asked.openQuestion()}
              agents={props.agents}
            />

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

            <If when={props.offline == null && sendError() !== ""}>
              <Text
                testID="workspace-detail-error"
                class="px-5 pb-2 text-[13px] text-destructive flex-none"
              >
                {sendError()}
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
              <If when={showsStoppedBar(agentSig())}>
                <StoppedAgentBar
                  agent={agentSig()}
                  asking={asking()?.agentId === agentSig().id}
                  disabled={
                    props.busy === true ||
                    props.offline != null ||
                    conversation().sending() != null
                  }
                  onStart={
                    props.onResume != null
                      ? () => void runAction(props.onResume, agentSig())
                      : undefined
                  }
                  onStartAndSend={() => asking()?.go()}
                  onCancel={() => asking.set(null)}
                />
              </If>
              <AgentDetailPermission
                agent={agentSig()}
                pending={props.pending ?? []}
                answeringId={props.answeringId}
                answerError={props.answerError}
                onAnswer={props.onAnswerPermission}
              />
              <AgentChatComposer
                agent={agentSig()}
                client={props.client}
                conversation={conversation()}
                onEdit={() => asking.set(null)}
                beforeSend={() => confirmStart(agentSig())}
                asleep={agentSig().status.type === "asleep"}
                onSend={(text, attachments) =>
                  submitSend(agentSig(), text, attachments)
                }
                placeholder={
                  agentSig().status.type === "asleep"
                    ? "Message to wake this agent"
                    : agentSig().status.type === "paused"
                      ? PAUSED_PLACEHOLDER
                      : undefined
                }
                sendBlocked={props.offline}
                working={
                  agentActionFlags(agentSig().status).canPause &&
                  props.onPause != null
                }
                onStop={
                  props.onPause != null
                    ? () => void runAction(props.onPause, agentSig())
                    : undefined
                }
                pickFiles={props.pickFiles}
                onBindDrop={(add) => {
                  dropPaths = add;
                }}
                onReady={props.onComposerReady}
                onBindPasteImage={props.onBindPasteImage}
                agents={props.agents}
                toolbar={
                  <ComposerToolbar
                    agent={agentSig()}
                    client={props.client}
                    providers={props.providers}
                    disabled={props.busy === true}
                  />
                }
              />
            </View>
          </ChatDropHost>
          <AgentSidePanel
            agent={agentSig()}
            client={props.client}
            providerLabel={providerLabel()}
            modelLabel={modelText()}
            {...props.side}
          />
          </View>
          );
        }}
      </If>
    </View>
  );
}
