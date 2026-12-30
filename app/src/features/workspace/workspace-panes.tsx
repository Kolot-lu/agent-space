import { Text, View } from "nsh";
import type { DaemonClient } from "../../api";
import type {
  Agent,
  AgentId,
  AttachmentId,
  LimitState,
  Message,
  PermissionMode,
  PermissionRequest,
  QuestionDto,
  Project,
  ProviderInfo,
  Task,
  TaskId,
} from "../../generated";
import type { CommandsStore } from "../commands";
import type { SessionsStore } from "../sessions";
import { ChangesPage } from "../changesets";
import { MemoryScreen } from "../memory";
import { MessagesScreen, messageNav } from "../messages";
import { PlanScreen } from "../plan";
import { RulesScreen } from "../rules";
import type { ProjectIconCache } from "../../api";
import {
  ProjectSettingsShell,
  type ProjectSettingsSection,
} from "../settings";
import { TasksScreen } from "../tasks";
import { AgentDetail } from "./agent-detail";
import { AgentsPage } from "./agents-page";
import type { WorkspaceDevice } from "./agent-side-panel";
import type { WorkspaceSelection } from "./agents-sidebar";
import { FeedScreen } from "./feed";
import {
  answerPermissionRequest,
  controlAgent,
  sendCoordinatorMessage,
  sendToAgent,
  type WorkspaceBusy,
} from "./workspace-actions";
import {
  ensureMessagesLoaded,
  syncUnreadFromMessages,
  type WorkspaceSignals,
} from "./workspace-data";
import type { AgentFacts } from "./agent-status";
import type { QuestionDialogController } from "../questions";

export type WorkspacePanesProps = {
  readonly project: Project;
  readonly client: DaemonClient;
  readonly store: WorkspaceSignals;
  readonly flags: WorkspaceBusy;
  readonly selection: WorkspaceSelection;
  readonly agents: readonly Agent[];
  /** `agents` and the removed ones, for views that name who did something. */
  readonly roster: readonly Agent[];
  readonly onRemoveAgent: (agent: Agent) => void;
  readonly coordinator: Agent | null;
  readonly selectedAgent: Agent | null;
  readonly tasks: readonly Task[] | null;
  readonly messages: readonly Message[] | null;
  readonly pending: readonly PermissionRequest[];
  readonly questions: () => readonly QuestionDto[];
  readonly highlightQuestionId?: string | null;
  readonly questionDialog: QuestionDialogController;
  readonly factsFor?: (agent: AgentId) => AgentFacts;
  readonly answeringId: string | null;
  readonly answerError: string | null;
  readonly busy: boolean;
  readonly error: string | null;
  /** Why nothing can be sent right now: the device is not connected. */
  readonly offline?: string | null;
  readonly loading: boolean;
  readonly tasksLoading: boolean;
  readonly messagesLoading: boolean;
  readonly commandsStore?: CommandsStore;
  readonly sessionsStore?: SessionsStore;
  readonly onSelectCommands?: () => void;
  readonly onSelectAgentById: (id: AgentId) => void;
  readonly openTaskId?: TaskId | null;
  readonly onNewAgent?: () => void;
  readonly onSelectRules?: () => void;
  readonly onOpenRepositories?: () => void;
  readonly onSelectFeed?: () => void;
  readonly onOpenSettingsSection?: (section: "secrets" | "repositories") => void;
  readonly providers?: readonly ProviderInfo[];
  readonly onSetupProvider?: () => void;
  readonly isReady?: (provider: string) => boolean;
  readonly iconCache?: ProjectIconCache;
  readonly onProjectRemoved?: () => void;
  readonly limits?: readonly LimitState[];
  readonly limitsNowMs?: number;
  readonly projectSettingsSection?: ProjectSettingsSection | null;
  /** Remote device of this session; omitted on this device. */
  readonly device?: WorkspaceDevice;
};

/**
 * Main workspace column: Feed, Agents, Tasks, Messages, settings, or agent detail.
 */
export function WorkspacePanes(props: WorkspacePanesProps) {
  return (
    <View class="flex-1 min-w-0 min-h-0 flex-col overflow-hidden">
      <If
        when={
          props.error != null &&
          props.error !== "" &&
          props.selection.type === "agent" &&
          props.selectedAgent == null
        }
      >
        <View class="flex-1 items-center justify-center px-6">
          <Text
            testID="workspace-load-error"
            class="text-[13px] text-destructive text-center"
          >
            {props.error}
          </Text>
        </View>
      </If>
      <If when={props.selection.type === "feed"}>
        <FeedScreen
          project={props.project}
          client={props.client}
          coordinator={props.coordinator}
          agents={props.roster}
          agentsLoaded={props.store.agents() != null}
          offline={props.offline}
          providers={props.providers}
          tasks={props.tasks}
          pending={props.pending}
          questions={props.questions}
          highlightQuestionId={props.highlightQuestionId}
          questionDialog={props.questionDialog}
          answeringId={props.answeringId}
          answerError={props.answerError}
          sendError={props.error}
          onSend={(
            text: string,
            permissionMode?: PermissionMode,
            attachments?: readonly AttachmentId[],
          ) =>
            sendCoordinatorMessage(
              props.client,
              props.project,
              props.store,
              text,
              permissionMode,
              attachments ?? [],
              props.coordinator?.id,
            )
          }
          onAnswer={(request, optionId) =>
            answerPermissionRequest(props.client, props.flags, request, optionId)
          }
          onSelectAgent={props.onSelectAgentById}
          onOpenTask={() => props.store.selection.set({ type: "tasks" })}
          preview={{
            deviceName: props.device?.name,
            viewOnly: props.device?.viewOnly,
            forwards: props.device?.forwards,
          }}
        />
      </If>
      <If when={props.selection.type === "agents"}>
        <AgentsPage
          project={props.project}
          agents={props.agents}
          providers={props.providers}
          pending={props.pending}
          commandsStore={props.commandsStore}
          busy={props.busy}
          onOpenAgent={(agent) => props.onSelectAgentById(agent.id)}
          onControl={(agent, command) => controlAgent(props.client, props.flags, agent, command)}
          onNewAgent={props.onNewAgent}
          onRemove={props.onRemoveAgent}
          onSelectCommands={props.onSelectCommands}
          factsFor={props.factsFor}
        />
      </If>
      <If when={props.selection.type === "tasks"}>
        <TasksScreen
          project={props.project}
          tasks={props.tasks}
          agents={props.roster}
          client={props.client}
          loading={props.tasksLoading || props.loading}
          openTaskId={props.openTaskId}
          onSelectAssignee={props.onSelectAgentById}
          onOpenRules={props.onSelectRules}
          onOpenRepositories={props.onOpenRepositories}
        />
      </If>
      <If when={props.selection.type === "plan"}>
        <PlanScreen
          project={props.project}
          client={props.client}
          waiting={props.pending.length + props.questions().length}
          onShowWaiting={props.onSelectFeed}
          onSelectAssignee={props.onSelectAgentById}
          onOpenRules={props.onSelectRules}
        />
      </If>
      <If when={props.selection.type === "messages"}>
        <MessagesScreen
          messages={props.messages}
          agents={props.roster}
          loading={props.messagesLoading || props.loading}
          actions={{
            client: props.client,
            project: props.project.id,
            nav: messageNav({
              rules: () => props.onSelectRules?.(),
              feed: () => props.onSelectFeed?.(),
              settings: (section) => props.onOpenSettingsSection?.(section),
            }),
          }}
        />
      </If>
      <If when={props.selection.type === "changes"}>
        <ChangesPage
          client={props.client}
          project={props.project.id}
          onClose={() => props.onSelectFeed?.()}
        />
      </If>
      <If when={props.selection.type === "memory"}>
        <MemoryScreen project={props.project} client={props.client} />
      </If>
      <If when={props.selection.type === "rules"}>
        <RulesScreen
          project={props.project}
          client={props.client}
          onOpenFeed={() => props.onSelectFeed?.()}
        />
      </If>
      <If when={props.selection.type === "settings"}>
        <ProjectSettingsShell
          client={props.client}
          project={props.project}
          iconCache={props.iconCache}
          onSetupProvider={props.onSetupProvider}
          isReady={props.isReady}
          onProjectRemoved={props.onProjectRemoved}
          initialSection={props.projectSettingsSection ?? undefined}
        />
      </If>
      <If when={props.selection.type === "agent" && props.selectedAgent != null}>
        <AgentDetail
          agent={props.selectedAgent}
          factsFor={props.factsFor}
          agents={props.roster}
          client={props.client}
          busy={props.busy}
          error={props.error}
          offline={props.offline}
          pending={props.pending}
          answeringId={props.answeringId}
          answerError={props.answerError}
          commandsStore={props.commandsStore}
          sessions={props.sessionsStore}
          onSelectCommands={props.onSelectCommands}
          onSession={(agent, command) =>
            controlAgent(props.client, props.flags, agent, command)
          }
          onRemove={props.onRemoveAgent}
          onPause={(agent) =>
            controlAgent(props.client, props.flags, agent, "pause")
          }
          onResume={(agent) =>
            controlAgent(props.client, props.flags, agent, "resume")
          }
          onStop={(agent) =>
            controlAgent(props.client, props.flags, agent, "stop")
          }
          providers={props.providers}
          side={{
            deviceName: props.device?.name,
            viewOnly: props.device?.viewOnly,
            forwards: props.device?.forwards,
          }}
          limits={props.limits}
          nowMs={props.limitsNowMs}
          onSend={(agent, text, attachments) =>
            sendToAgent(props.client, agent, text, attachments)
          }
          onAnswerPermission={(request, optionId) =>
            answerPermissionRequest(props.client, props.flags, request, optionId)
          }
          onTurnFinished={() => {
            void ensureMessagesLoaded(
              props.client,
              props.project,
              props.store,
            ).then(() => syncUnreadFromMessages(props.store));
          }}
        />
      </If>
    </View>
  );
}
