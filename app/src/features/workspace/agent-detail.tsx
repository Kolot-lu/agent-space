import { Text, View, effect, signal } from "nsh";
import { errorMessage, type DaemonClient } from "../../api";
import type {
  Agent,
  AttachmentId,
  LimitState,
  PermissionMode,
  PermissionRequest,
  ProviderInfo,
} from "../../generated";
import { agentCommandHintFor, type CommandsStore } from "../commands";
import {
  createPermissionModeChange,
  type AnswerPermissionFn,
} from "../permissions";
import { createModelCatalog, modelLabel } from "../settings/model-catalog";
import { EmptyState, displayNameOf } from "../../ui";
import { ActivityStream } from "./activity-stream";
import { AgentChatComposer } from "./agent-chat-composer";
import { AgentDetailHeader } from "./agent-detail-header";
import { ChatDropHost } from "./chat-drop-host";
import type { PickChatFilesFn } from "./pick-chat-files";
import type { ComposerHandle } from "../../ui";
import { AgentOpenQuestion } from "./agent-open-question";
import { createAgentQuestions } from "./agent-question";
import { AgentDetailPermission } from "./agent-detail-permission";
import { AgentLimitBanner } from "./agent-limit-banner";
import { AgentSidePanel, type AgentSideOptions } from "./agent-side-panel";
import { agentActionFlags } from "./agent-actions";
import type { AgentActionHandlers } from "./agent-actions-props";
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
  readonly onSend?: (
    agent: Agent,
    text: string,
    attachments?: readonly AttachmentId[],
  ) => void | Promise<void>;
  readonly pickFiles?: PickChatFilesFn;
  /** Screenshot harness: show the drop overlay without a real drag. */
  readonly previewDrop?: {
    readonly fileCount: number;
    readonly names: readonly string[];
  };
  readonly onComposerReady?: (handle: ComposerHandle) => void;
  readonly onBindPasteImage?: (
    paste: (bytes: Uint8Array, mime: string) => Promise<void>,
  ) => void;
  readonly onAnswerPermission?: AnswerPermissionFn;
  readonly onTurnFinished?: () => void;
  readonly providers?: readonly ProviderInfo[];
  /** Active provider limits from `list_limits`. */
  readonly limits?: readonly LimitState[];
  /** Clock for relative "in N min" text (minute tick). */
  readonly nowMs?: number;
  /** Project agents, used to name an answering agent on a question. */
  readonly agents?: readonly Agent[];
  /** Device name, view-only flag and test hooks of the Details / Preview column. */
  readonly side?: AgentSideOptions;
} & AgentActionHandlers;

/**
 * Agent header, activity stream, Pause / Resume / Stop, and Send input.
 */
export function AgentDetail(props: AgentDetailProps) {
  const draft = signal("");
  const localError = signal<string | null>(null);
  let dropPaths: ((paths: readonly string[]) => Promise<void>) | null = null;
  const modeChange = createPermissionModeChange();
  const catalog = props.client != null ? createModelCatalog(props.client) : null;
  const asked = createAgentQuestions({
    client: () => props.client,
    agent: () => props.agent,
  });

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

  async function submitSend(
    agent: Agent,
    text: string,
    attachments: readonly AttachmentId[],
  ): Promise<void> {
    const trimmed = text.trim();
    if (trimmed === "" && attachments.length === 0) {
      localError.set("Enter a message to send.");
      return;
    }
    if (props.onSend == null) {
      return;
    }
    localError.set(null);
    try {
      await props.onSend(agent, trimmed, attachments);
      draft.set("");
    } catch (err) {
      localError.set(errorMessage(err));
      throw err;
    }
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
            enabled={
              props.client != null &&
              agentActionFlags(agentSig().status).canSend
            }
            targetName={agentSig().name}
            onDropPaths={(paths) => {
              void dropPaths?.(paths);
            }}
            previewDrop={props.previewDrop}
          >
            <AgentDetailHeader
              agent={agentSig()}
              busy={props.busy}
              clientPresent={props.client != null}
              showLimit={showLimit()}
              waitLabel={asked.waitLabel()}
              limit={activeLimit()}
              nowMs={props.nowMs}
              commandHint={commandHint()}
              onSelectCommands={props.onSelectCommands}
              providerLabel={providerLabel()}
              modelLabel={modelText()}
              modeBusy={modeChange.busy()}
              modeError={modeChange.error()}
              onChangeMode={(mode) => changeMode(agentSig(), mode)}
              onPause={props.onPause}
              onResume={props.onResume}
              onStop={props.onStop}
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
              <AgentChatComposer
                agent={agentSig()}
                client={props.client}
                draft={draft()}
                onDraft={(value) => draft.set(value)}
                onSend={(text, attachments) =>
                  submitSend(agentSig(), text, attachments)
                }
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
                pickFiles={props.pickFiles}
                onBindDrop={(add) => {
                  dropPaths = add;
                }}
                onReady={props.onComposerReady}
                onBindPasteImage={props.onBindPasteImage}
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
